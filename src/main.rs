mod aura_ui;
#[allow(unused_imports)]
pub(crate) use arena_of_ideas::async_pvp;
pub(crate) use arena_of_ideas::battle;
mod board;
mod card_ui;
pub(crate) use arena_of_ideas::cards;
pub(crate) use arena_of_ideas::core_cards;
pub(crate) use arena_of_ideas::core_combat;
pub(crate) use arena_of_ideas::core_run;
mod core_tabletop;
mod forge_ui;
mod hud;
mod layout;
mod materials;
pub(crate) use arena_of_ideas::outworld;
mod outworld_ui;
mod portraits;
mod presets;
mod pure_mode;
mod replay;
pub(crate) use arena_of_ideas::rich_text;
#[allow(unused_imports)]
pub(crate) use arena_of_ideas::run;
mod tabletop;

#[cfg(test)]
#[path = "."]
mod battle_tests {
    #[allow(unused_imports)]
    pub use crate::battle::*;
    #[path = "battle/tests.rs"]
    mod tests;
}

#[cfg(test)]
#[path = "."]
mod run_tests {
    #[allow(unused_imports)]
    pub use crate::battle::{Outcome, StackedTeam};
    #[allow(unused_imports)]
    pub use crate::run::*;
    #[path = "run/tests.rs"]
    mod tests;
}

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::WindowResolution,
};

use bevy::input::ButtonInput;
use aura_ui::{AuraCap, AuraTab, TeamBanner, setup_aura_ui, update_aura_ui};
use battle::Side;
use board::{
    Board, BoardAction, animate_cards, apply_board_actions, handle_board_input, run_battle,
    setup_board, spawn_summons, update_fps_text,
};
use card_ui::CardArtEngine;
use core_tabletop::{CoreTabletopPlugin, CoreWalkConfig};
use forge_ui::{ForgeStudio, handle_forge_input, setup_forge_ui, update_forge_ui};
use hud::{dock_buttons, fit_stage, setup_hud, update_hud};
use materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial};
use outworld_ui::{
    AppMode, OutworldPlugin, OutworldWalkConfig, RarityLadderShotConfig, is_pure_legacy_mode,
};
use presets::PRESETS;
use tabletop::{TabletopPlugin, TabletopShotsConfig};

#[derive(Clone, Copy)]
enum HoverTarget {
    AuraTab(Side, usize, usize),
    AuraCap(Side, usize),
    TeamBanner(Side, usize),
}

fn parse_hover_aura(s: &str) -> Option<HoverTarget> {
    let (side, rest) = match s.strip_prefix('e').or_else(|| s.strip_prefix('E')) {
        Some(r) => (Side::Enemy, r),
        None => (
            Side::You,
            s.strip_prefix('y').or_else(|| s.strip_prefix('Y')).unwrap_or(s),
        ),
    };
    let (lane_s, slot_s) = match rest.split_once(':') {
        Some((l, sl)) => (l, Some(sl)),
        None => (rest, None),
    };
    let lane: usize = lane_s.parse().ok()?;
    if !(1..=layout::LANES).contains(&lane) {
        return None;
    }
    match slot_s {
        Some("cap") => Some(HoverTarget::AuraCap(side, lane - 1)),
        Some(n) => Some(HoverTarget::AuraTab(side, lane - 1, n.parse().ok()?)),
        None => Some(HoverTarget::AuraTab(side, lane - 1, 0)),
    }
}

fn parse_hover_banner(s: &str) -> Option<HoverTarget> {
    let (side, rest) = match s.strip_prefix('e').or_else(|| s.strip_prefix('E')) {
        Some(r) => (Side::Enemy, r),
        None => (
            Side::You,
            s.strip_prefix('y').or_else(|| s.strip_prefix('Y')).unwrap_or(s),
        ),
    };
    let slot: usize = rest.parse().ok()?;
    Some(HoverTarget::TeamBanner(side, slot))
}

/// Scripted captures for checking the walk without a mouse:
/// - `--screenshot PATH`: the board as it opens (Pure Mode Round 1 by default).
/// - `--preset SLUG`: load a legacy encounter preset (`standard|vanguard|pack|stress`).
/// - `--round N`: jump Pure Mode run to Round N (`1..=12`).
/// - `--buy 0,1`: buy shop slots in Pure Mode Prep.
/// - `--reroll` / `--freeze`: exercise Shop reroll (1g) / freeze (free).
/// - `--champion` / `--top3`: open Today's Champion inspect or Top-3 Contenders panel.
/// - `--pure-stack`: stage a 4-deep lane stack within Tier Budget + Hand.
/// - `--pure-awaken`: trigger 3-copy Awaken + T+1 Discover-1-of-3 modal (full rendered cards).
/// - `--pure-partners`: stage owned Awoken cards highlighting curated fusion partners in Shop & Hand.
/// - `--pure-fuse [curated|unknown]`: trigger curated Fusion + Discover, or Undiscovered-pair Pitch.
/// - `--pure-crown`: stage a Round 12 Crown Fight lineup (pair with `--walk 999` for Crown Victory + Top-3).
/// - `--walk N`: place cards if empty and play N beats (`999` plays to the end).
/// - `--team "A,B,C,D,E"`: with `--walk`, put these cards in lanes 1–5 (legacy preset mode).
/// - `--mid`: with `--walk`, shoot just after the last beat lands, mid-flight.
/// - `--fan N` / `--fan eN`: fan your (or the enemy's) lane N stack.
/// - `--hover-aura [y|e]N[:0|1|cap]`: hover that lane's aura tab or `+N auras` cap.
/// - `--hover-banner [y|e]S`: hover that Team Flank banner (0-indexed).
/// - `--reset` / `--next-round`: after the walk, press Reset or Next Round.
/// - `--drag hold|swap|inspect`: legacy drag/inspect capture script.
/// - `--settle N`: wait N frames before the shot (default 50).
#[derive(Resource)]
struct AutoRun {
    path: PathBuf,
    preset: Option<usize>,
    preset_loaded: bool,
    round: Option<u32>,
    buy_slots: Vec<usize>,
    reroll: bool,
    freeze: bool,
    open_champion: bool,
    open_top3: bool,
    pure_stack: bool,
    pure_awaken: bool,
    pure_partners: bool,
    pure_fuse: Option<bool>,
    pure_crown: bool,
    pure_setup_done: bool,
    next_round: bool,
    walk: Option<u32>,
    fast: bool,
    reset: bool,
    team: Option<Vec<String>>,
    mid: bool,
    fan: Option<(Side, usize)>,
    hover: Option<HoverTarget>,
    drag: Option<String>,
    open_forge: bool,
    open_forge_zoom: bool,
    frame: u32,
    stepped: u32,
    settle: u32,
    taken: bool,
    exit_countdown: u32,
}

/// Async PvP client configuration read from CLI flags (`--pvp-url`, `--player-tag`) or env vars
/// (`ARENA_PVP_URL`, `ARENA_PLAYER_TAG`). Defaults smoothly to local offline mode when unset.
#[derive(Resource, Clone, Debug)]
pub struct PvpLaunchConfig {
    pub server_url: Option<String>,
    pub player_tag: String,
}

impl Default for PvpLaunchConfig {
    fn default() -> Self {
        Self {
            server_url: None,
            player_tag: "You".to_string(),
        }
    }
}

struct CliConfig {
    app_mode: AppMode,
    core_walk: Option<CoreWalkConfig>,
    tabletop_shots: Option<TabletopShotsConfig>,
    outworld_walk: Option<OutworldWalkConfig>,
    rarity_ladder: Option<RarityLadderShotConfig>,
    pvp_config: PvpLaunchConfig,
    auto_run: Option<AutoRun>,
}

fn parse_cli() -> CliConfig {
    let mut args = std::env::args().skip(1);
    let mut server_url = std::env::var("ARENA_PVP_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut player_tag = std::env::var("ARENA_PLAYER_TAG")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "You".to_string());
    let mut legacy_requested = false;
    let mut outworld_legacy_requested = false;
    let mut core_walk_dir: Option<PathBuf> = None;
    let mut tabletop_shots_dir: Option<PathBuf> = None;
    let mut outworld_walk_dir: Option<PathBuf> = None;
    let mut rarity_ladder_path: Option<PathBuf> = None;
    let mut outworld_seed: u64 = 0xA2E4_0036;
    let mut path = None;
    let mut preset = None;
    let mut round = None;
    let mut buy_slots = Vec::new();
    let mut reroll = false;
    let mut freeze = false;
    let mut open_champion = false;
    let mut open_top3 = false;
    let mut pure_stack = false;
    let mut pure_awaken = false;
    let mut pure_partners = false;
    let mut pure_fuse = None;
    let mut pure_crown = false;
    let mut next_round = false;
    let mut walk = None;
    let mut fast = false;
    let mut reset = false;
    let mut team = None;
    let mut mid = false;
    let mut fan = None;
    let mut hover = None;
    let mut drag = None;
    let mut open_forge = false;
    let mut open_forge_zoom = false;
    let mut settle = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--core-walk" => {
                core_walk_dir = args.next().map(PathBuf::from);
            }
            "--tabletop-shots" => {
                tabletop_shots_dir = args.next().map(PathBuf::from);
            }
            "--outworld-legacy" => {
                outworld_legacy_requested = true;
            }
            "--outworld-walk" => {
                outworld_walk_dir = args.next().map(PathBuf::from);
            }
            "--rarity-ladder-shot" => {
                rarity_ladder_path = args.next().map(PathBuf::from);
            }
            "--seed" => {
                if let Some(s) = args.next().and_then(|v| v.parse::<u64>().ok()) {
                    outworld_seed = s;
                }
            }
            "--pure" => legacy_requested = true,
            "--pvp-url" => {
                server_url = args
                    .next()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }
            "--player-tag" => {
                if let Some(tag) = args.next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                    player_tag = tag;
                }
            }
            "--screenshot" => {
                legacy_requested = true;
                path = args.next().map(PathBuf::from);
            }
            "--preset" => {
                legacy_requested = true;
                preset = args.next().and_then(|s| presets::preset_by_slug(&s));
            }
            "--round" => {
                legacy_requested = true;
                round = args.next().and_then(|s| s.parse().ok());
            }
            "--buy" => {
                legacy_requested = true;
                if let Some(s) = args.next() {
                    buy_slots.extend(s.split(',').filter_map(|p| p.trim().parse::<usize>().ok()));
                }
            }
            "--reroll" => {
                legacy_requested = true;
                reroll = true;
            }
            "--freeze" => {
                legacy_requested = true;
                freeze = true;
            }
            "--champion" => {
                legacy_requested = true;
                open_champion = true;
            }
            "--top3" => {
                legacy_requested = true;
                open_top3 = true;
            }
            "--pure-stack" => {
                legacy_requested = true;
                pure_stack = true;
            }
            "--pure-awaken" => {
                legacy_requested = true;
                pure_awaken = true;
            }
            "--pure-partners" => {
                legacy_requested = true;
                pure_partners = true;
            }
            "--pure-fuse" => {
                legacy_requested = true;
                let curated = args
                    .next()
                    .map(|s| !s.eq_ignore_ascii_case("unknown"))
                    .unwrap_or(true);
                pure_fuse = Some(curated);
            }
            "--pure-crown" => {
                legacy_requested = true;
                pure_crown = true;
            }
            "--next-round" => {
                legacy_requested = true;
                next_round = true;
            }
            "--walk" => {
                legacy_requested = true;
                walk = args.next().and_then(|s| s.parse().ok());
            }
            "--fast" => fast = true,
            "--reset" => {
                legacy_requested = true;
                reset = true;
            }
            "--team" => {
                legacy_requested = true;
                team = args
                    .next()
                    .map(|s| s.split(',').map(|n| n.trim().to_string()).collect())
            }
            "--mid" => mid = true,
            "--fan" => {
                legacy_requested = true;
                fan = args.next().and_then(|s| {
                    let (side, n) = match s.strip_prefix('e') {
                        Some(n) => (Side::Enemy, n),
                        None => (Side::You, s.as_str()),
                    };
                    let lane: usize = n.parse().ok()?;
                    (1..=layout::LANES).contains(&lane).then_some((side, lane - 1))
                })
            }
            "--hover-aura" => {
                legacy_requested = true;
                hover = args.next().and_then(|s| parse_hover_aura(&s));
            }
            "--hover-banner" => {
                legacy_requested = true;
                hover = args.next().and_then(|s| parse_hover_banner(&s));
            }
            "--drag" => {
                legacy_requested = true;
                drag = args.next();
            }
            "--forge" => {
                legacy_requested = true;
                open_forge = true;
            }
            "--forge-zoom" => {
                legacy_requested = true;
                open_forge = true;
                open_forge_zoom = true;
            }
            "--settle" => settle = args.next().and_then(|s| s.parse().ok()),
            _ => {}
        }
    }
    let mode = if core_walk_dir.is_some() {
        AppMode::CoreAutobattler
    } else if tabletop_shots_dir.is_some() {
        AppMode::Tabletop
    } else if outworld_legacy_requested
        || outworld_walk_dir.is_some()
        || rarity_ladder_path.is_some()
    {
        AppMode::Outworld
    } else if legacy_requested {
        AppMode::PureLegacy
    } else {
        AppMode::CoreAutobattler
    };
    let core_walk = core_walk_dir.map(|output_dir| CoreWalkConfig {
        output_dir,
        seed: outworld_seed,
    });
    let tabletop_shots = tabletop_shots_dir.map(|output_dir| TabletopShotsConfig {
        output_dir,
        seed: outworld_seed,
    });
    let outworld_walk = outworld_walk_dir.map(|output_dir| OutworldWalkConfig {
        output_dir,
        seed: outworld_seed,
    });
    let rarity_ladder = rarity_ladder_path.map(|output_path| RarityLadderShotConfig {
        output_path,
    });
    let auto = path.map(|path| AutoRun {
        path,
        preset,
        preset_loaded: false,
        round,
        buy_slots,
        reroll,
        freeze,
        open_champion,
        open_top3,
        pure_stack,
        pure_awaken,
        pure_partners,
        pure_fuse,
        pure_crown,
        pure_setup_done: false,
        next_round,
        walk,
        fast,
        reset,
        team,
        mid,
        fan,
        hover,
        drag,
        open_forge,
        open_forge_zoom,
        frame: 0,
        stepped: 0,
        settle: settle.unwrap_or(if mid { 4 } else { 50 }),
        taken: false,
        exit_countdown: 15,
    });
    CliConfig {
        app_mode: mode,
        core_walk,
        tabletop_shots,
        outworld_walk,
        rarity_ladder,
        pvp_config: PvpLaunchConfig {
            server_url,
            player_tag,
        },
        auto_run: auto,
    }
}

fn main() {
    let CliConfig {
        app_mode,
        core_walk,
        tabletop_shots,
        outworld_walk,
        rarity_ladder,
        pvp_config,
        auto_run,
    } = parse_cli();
    let mut app = App::new();

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Arena of Ideas".into(),
            resolution: WindowResolution::new(1600, 900),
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
        CoreTabletopPlugin,
        TabletopPlugin,
        OutworldPlugin,
    ))
    .insert_resource(ClearColor(Color::srgb(0.02, 0.016, 0.014)))
    .insert_resource(app_mode)
    .insert_resource(pvp_config)
    .insert_resource(CardArtEngine::load_default())
    .add_message::<BoardAction>()
    .add_systems(
        Startup,
        (setup_board, setup_hud, setup_aura_ui, setup_forge_ui)
            .chain()
            .run_if(is_pure_legacy_mode),
    )
    .add_systems(
        Update,
        (
            fit_stage,
            (
                handle_forge_input,
                dock_buttons,
                handle_board_input,
                apply_board_actions,
                run_battle,
                spawn_summons,
                animate_cards,
                update_hud,
                update_aura_ui,
                update_forge_ui,
            )
                .chain(),
            update_fps_text,
        )
            .run_if(is_pure_legacy_mode),
    )
    .add_systems(Update, manual_screenshot);

    if let Some(cfg) = core_walk {
        app.insert_resource(cfg);
    }

    if let Some(cfg) = tabletop_shots {
        app.insert_resource(cfg);
    }

    if let Some(cfg) = outworld_walk {
        app.insert_resource(cfg);
    }

    if let Some(cfg) = rarity_ladder {
        app.insert_resource(cfg);
    }

    if let Some(auto) = auto_run {
        app.insert_resource(auto).add_systems(
            Update,
            drive_auto_run
                .before(handle_board_input)
                .run_if(is_pure_legacy_mode),
        );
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn drive_auto_run(
    mut commands: Commands,
    mut auto: ResMut<AutoRun>,
    mut forge: ResMut<ForgeStudio>,
    board: Res<Board>,
    diagnostics: Res<DiagnosticsStore>,
    mut windows: Query<&mut Window>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    tabs: Query<(&AuraTab, &UiGlobalTransform)>,
    caps: Query<(&AuraCap, &UiGlobalTransform)>,
    banners: Query<(&TeamBanner, &UiGlobalTransform)>,
    mut actions: MessageWriter<BoardAction>,
    mut exit: MessageWriter<AppExit>,
) {
    auto.frame += 1;
    if auto.open_forge && !forge.open && auto.frame >= 4 {
        forge.open = true;
        forge.card_zoom = auto.open_forge_zoom;
        if auto.open_forge_zoom {
            forge.hover_tilt = Vec2::new(0.75, -0.30);
        }
        forge.dirty = true;
    }
    if let Some(idx) = auto.preset
        && !auto.preset_loaded
        && auto.frame >= 5
    {
        auto.preset_loaded = true;
        actions.write(BoardAction::LoadPreset(idx));
        return;
    }
    if !auto.pure_setup_done && auto.preset.is_none() && auto.frame >= 6 {
        auto.pure_setup_done = true;
        if let Some(r) = auto.round {
            actions.write(BoardAction::JumpRound(r));
        }
        if auto.pure_stack {
            actions.write(BoardAction::DemoStack);
        } else if auto.pure_awaken {
            actions.write(BoardAction::DemoAwaken);
        } else if auto.pure_partners {
            actions.write(BoardAction::DemoPartners);
        } else if let Some(curated) = auto.pure_fuse {
            actions.write(BoardAction::DemoFuse { curated });
        } else if auto.pure_crown {
            actions.write(BoardAction::DemoCrown);
        }
        if auto.reroll {
            actions.write(BoardAction::RerollShop);
        }
        for slot in auto.buy_slots.clone() {
            actions.write(BoardAction::BuyShop(slot));
        }
        if auto.freeze {
            actions.write(BoardAction::ToggleFreeze);
        }
        if auto.open_champion {
            actions.write(BoardAction::ToggleChampion);
        }
        if auto.open_top3 {
            actions.write(BoardAction::ToggleTop3);
        }
        return;
    }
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
                if board.pure_active {
                    let has_any = board.you_lanes.iter().any(|s| !s.is_empty());
                    if !has_any {
                        if board.you_hand.is_empty() {
                            actions.write(BoardAction::BuyShop(0));
                        }
                        actions.write(BoardAction::AutoPlace(None));
                    }
                } else {
                    let preset_places = auto
                        .preset
                        .is_some_and(|i| PRESETS[i].you.iter().any(|s| s.is_some()));
                    if auto.team.is_some() || !preset_places {
                        actions.write(BoardAction::AutoPlace(auto.team.clone()));
                    }
                }
                return;
            }
            18 => {
                if board.pure_active && board.you_lanes.iter().all(|s| s.is_empty()) {
                    actions.write(BoardAction::AutoPlace(None));
                }
                return;
            }
            30 => {
                if auto.fast {
                    actions.write(BoardAction::SetSpeed(8));
                }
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
                if auto.next_round {
                    auto.next_round = false;
                    actions.write(BoardAction::NextRound);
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
    if auto.frame >= 14
        && let Some((side, lane)) = auto.fan.take()
    {
        actions.write(BoardAction::Fan(side, lane));
        return;
    }
    if let Some(target) = auto.hover
        && let Ok(mut window) = windows.single_mut()
    {
        let phys = match target {
            HoverTarget::AuraTab(side, lane, slot) => tabs
                .iter()
                .find(|(t, _)| t.side == side && t.lane == lane && t.slot == slot)
                .map(|(_, gt)| gt.translation),
            HoverTarget::AuraCap(side, lane) => caps
                .iter()
                .find(|(c, _)| c.side == side && c.lane == lane)
                .map(|(_, gt)| gt.translation),
            HoverTarget::TeamBanner(side, slot) => banners
                .iter()
                .find(|(b, _)| b.side == side && b.slot == slot)
                .map(|(_, gt)| gt.translation),
        };
        if let Some(p) = phys {
            let sf = window.scale_factor();
            window.set_cursor_position(Some(p / sf));
        }
    }
    if auto.settle > 0 {
        auto.settle -= 1;
    } else if !auto.taken {
        auto.taken = true;
        if let (Some(fps), Some(ms)) = (
            diagnostics
                .get(&FrameTimeDiagnosticsPlugin::FPS)
                .and_then(|d| d.smoothed()),
            diagnostics
                .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
                .and_then(|d| d.smoothed()),
        ) {
            eprintln!("capture_perf: fps={fps:.1} frame_ms={ms:.2}");
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(auto.path.clone()));
    } else if auto.exit_countdown > 0 {
        auto.exit_countdown -= 1;
    } else {
        exit.write(AppExit::Success);
    }
}
