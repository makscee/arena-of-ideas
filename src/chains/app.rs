use super::render::Scene;
use super::{battle_ui, journal::Journal, model::*, render::*, shop_ui, walk::Walk};
use crate::materials::{CardSurfaceMaterial, ShadowMaterial};
use bevy::{
    prelude::*,
    window::{WindowEvent, WindowResolution},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Shop(shop_ui::Control),
    Offer(usize),
    Cell(usize),
    Confirm,
    Cancel,
    Peek,
    Close,
    Infuse,
    Reverse,
    Undo,
    Sell,
    Fight,
    Pause,
    Step,
    Back,
    Skip,
    Review,
    Jump(usize),
    Continue,
    Advance,
    Battle(battle_ui::Control),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Choice {
    #[default]
    Idle,
    Offer(usize),
    Owned(usize),
    Infuse,
    Receiver(usize),
    Pair(usize, usize),
}
#[derive(Default, Serialize)]
pub struct Playback {
    pub cursor: usize,
    pub reached: usize,
    pub paused: bool,
    #[serde(skip_serializing_if = "battle_ui::Speed::normal")]
    pub speed: battle_ui::Speed,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<battle_ui::Panel>,
}
#[derive(Resource, Serialize)]
pub struct Game {
    pub run: Run,
    pub shop_ui: shop_ui::State,
    pub choice: Choice,
    pub peek: bool,
    pub playback: Playback,
    #[serde(skip)]
    pub focus: Option<Action>,
    #[serde(skip)]
    pub return_focus: Option<Action>,
    #[serde(skip)]
    pub elapsed: f32,
    // The chosen seed travels in the restart action, including on journal replay.
    #[serde(skip)]
    pub next_seed: u64,
}
impl Game {
    pub fn new(seed: u64) -> Self {
        Self {
            run: Run::new(seed),
            shop_ui: default(),
            choice: Choice::Idle,
            peek: false,
            playback: Playback::default(),
            focus: None,
            return_focus: None,
            elapsed: 0.,
            next_seed: crate::campaign::fresh_seed(),
        }
    }
    pub fn view(&self) -> Scene {
        let mut scene = Scene::default();
        if self.run.battle.is_some() {
            battle_ui::view(self, &mut scene)
        } else {
            shop_ui::view(self, &mut scene)
        }
        scene
    }
    pub fn accept(&mut self, a: Action) -> bool {
        if self.peek {
            if !matches!(a, Action::Close | Action::Cancel) {
                return false;
            }
            self.peek = false;
            self.focus = self.return_focus.take();
            return true;
        }
        if self.run.battle.is_none() && shop_ui::handles(self, a) {
            return shop_ui::control(self, a);
        }
        if a == Action::Peek && self.run.battle.is_none() {
            self.shop_ui.clear_pointer();
            self.peek = true;
            self.return_focus = self.focus;
            self.focus = Some(Action::Close);
            return true;
        }
        let ok = if self.run.battle.is_some() {
            battle_ui::accept(self, a)
        } else {
            shop_ui::accept(self, a)
        };
        if ok {
            self.focus = if self.run.battle.is_some() {
                battle_ui::focus_after(self, a)
            } else {
                None
            };
            self.elapsed = 0.;
        }
        ok
    }
    pub fn key(&mut self, k: KeyCode, shift: bool, scene: &Scene) -> Option<Action> {
        use Action::*;
        use KeyCode::*;
        if k == Tab {
            let items = &scene.targets;
            let n = items.len();
            if n == 0 {
                return None;
            }
            let current = items.iter().position(|(_, a)| Some(*a) == self.focus);
            let i = if shift {
                (current.unwrap_or(0) + n - 1) % n
            } else {
                (current.map_or(0, |i| i + 1)) % n
            };
            self.focus = Some(items[i].1);
            return None;
        }
        if k == Escape {
            return Some(Cancel);
        }
        if k == Enter {
            return self.focus.or_else(|| scene.has(Confirm).then_some(Confirm));
        }
        if self.peek {
            return None;
        }
        if self.run.battle.is_none()
            && let Some(a) = shop_ui::key(self, k, scene)
        {
            return Some(a);
        }
        let action = match k {
            Space => Action::Pause,
            _ => return None,
        };
        scene.has(action).then_some(action)
    }
}

pub fn launch(seed: u64, window: Option<(u32, u32)>, capture: Option<PathBuf>) {
    let (w, h) = window.unwrap_or((1600, 900));
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Arena of Ideas · Chains".into(),
            resolution: WindowResolution::new(w, h),
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        MaterialPlugin::<CardSurfaceMaterial>::default(),
        MaterialPlugin::<ShadowMaterial>::default(),
    ))
    .insert_resource(ClearColor(color(0x05050a)))
    .insert_resource(Game::new(seed))
    .insert_resource(Journal::new(seed))
    .init_resource::<DisplayState>()
    .init_resource::<Motion>()
    .add_systems(Startup, setup_table3d)
    .add_systems(Update, (fit_table_stage, draw, animate_table3d).chain());
    if let Some(dir) = capture {
        app.insert_resource(Walk::new(dir, Vec2::new(w as f32, h as f32)))
            .add_systems(Update, super::walk::drive.before(draw));
    } else {
        app.add_systems(Update, input.before(draw));
    }
    app.run();
}

#[derive(Resource, Default)]
struct DisplayState {
    battle_cursor: Option<WindowEvent>,
    hover: Option<Action>,
    scene: Scene,
    hud: HudSnapshot,
    initialized: bool,
}

fn input(
    mut game: ResMut<Game>,
    mut log: ResMut<Journal>,
    mut display: ResMut<DisplayState>,
    window: Single<&Window>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: (Res<ButtonInput<MouseButton>>, MessageReader<WindowEvent>),
    time: Res<Time>,
) {
    let (mouse, mut events) = pointer;
    if !window.focused {
        events.clear();
        game.shop_ui.clear_pointer();
        display.hover = None;
        return;
    }
    let hover = window
        .cursor_position()
        .and_then(|pos| display.scene.hit(design_point(window.size(), pos)));
    if game.run.battle.is_none() {
        let cursor = display.battle_cursor.take();
        shop_ui::input(
            &mut game,
            &mut log,
            &display.scene,
            window.size(),
            keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            cursor.iter().chain(events.read()),
        );
        display.hover = hover;
        return;
    }
    // Carry only the latest cursor location back to the shop. Without it a
    // second click on Continue can reuse Fight's position from the last shop.
    for event in events.read() {
        if matches!(
            event,
            WindowEvent::CursorMoved(_) | WindowEvent::CursorLeft(_)
        ) {
            display.battle_cursor = Some(event.clone());
        }
    }
    let scene = &display.scene;
    let mut a = None;
    if mouse.just_pressed(MouseButton::Left) {
        a = hover;
    } else if let Some(key) = keys
        .get_just_pressed()
        .find(|k| !matches!(k, KeyCode::ShiftLeft | KeyCode::ShiftRight))
    {
        a = game.key(
            *key,
            keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            scene,
        );
    }
    display.hover = hover;
    if a.is_none()
        && !game.playback.paused
        && let Some(t) = &game.run.battle
        && game.playback.cursor < t.ticks.len()
    {
        let seconds = battle_ui::duration(t, &game.playback);
        game.elapsed += time.delta_secs();
        if game.elapsed >= seconds {
            a = Some(Action::Advance)
        }
    }
    if let Some(action) = a {
        log.apply(&mut game, action);
    }
}

pub fn design_point(size: Vec2, pos: Vec2) -> Vec2 {
    (pos - size * 0.5) / scale(size) + DESIGN * 0.5
}

fn scale(size: Vec2) -> f32 {
    crate::layout::fit_scale(size)
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    game: Res<Game>,
    mut display: ResMut<DisplayState>,
    window: Single<&Window>,
    art: Res<Art>,
    assets: Res<table3d::Table3dAssets>,
    mut tex_cache: ResMut<card_tex::CardTexCache>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut table3d: ResMut<Table3dState>,
    animation: (Res<Time>, ResMut<Motion>, ResMut<Journal>),
) {
    let (time, mut motion, mut journal) = animation;
    let size = window.size();
    if size.min_element() <= 0. {
        return;
    }
    let mut scene = game.view();
    scene.highlight(game.shop_ui.hover.or(display.hover), game.focus);
    let cue = journal.cue.take();
    if let Some((choice, action)) = cue {
        motion.begin(time.elapsed_secs(), &game, choice, action);
    } else if !display.initialized {
        motion.begin(time.elapsed_secs(), &game, Choice::Idle, Action::Continue);
    }

    // Reconcile persistent 3D card/shadow/connector/beam/overlay entities without despawning on hover.
    if cue.is_some() || !display.initialized || display.scene != scene {
        reconcile_table3d(
            &mut commands,
            &scene,
            &assets,
            &mut tex_cache,
            &mut images,
            &mut surface_mats,
            &mut shadow_mats,
            &mut table3d,
        );
    }

    // Rebuild 2D HUD children inside CoreHudRoot only when HUD items/deltas/captions/notes changed.
    let hud_snap = scene.hud_snapshot();
    if cue.is_some() || !display.initialized || display.hud != hud_snap {
        scene.populate_hud(&mut commands, table3d.hud_root, &art, &motion);
        display.hud = hud_snap;
    }

    display.scene = scene;
    display.initialized = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    #[test]
    fn peek_is_modal_and_restores_pending_infuse_and_focus() {
        let mut game = Game::new(28);
        let well_dir = game.run.shop.offers[4].unwrap().dir;
        for a in [
            Offer(4),
            Cell(4),
            Offer(0),
            Cell(5),
            Infuse,
            Cell(4),
            Cell(5),
        ] {
            assert!(game.accept(a));
        }
        game.focus = Some(Confirm);
        assert!(game.accept(Peek));
        assert_eq!(game.view().targets.len(), 1);
        for a in [Confirm, Undo, Cell(4), Fight, Reverse] {
            assert!(!game.accept(a));
        }
        assert!(game.accept(Cancel));
        assert_eq!(game.focus, Some(Confirm));
        assert!(game.accept(Confirm));
        assert_eq!(game.run.shop.board[4].unwrap().dir, well_dir);
        assert_eq!(game.run.shop.board[4].unwrap().donor, Some(Id::Bolt));
        assert_eq!(game.run.shop.gold, 0);
    }
    #[test]
    fn scaled_targets_stay_inside_the_stage() {
        let mut game = Game::new(28);
        for action in [Offer(4), Cell(4), Fight, Skip, Continue] {
            let scene = game.view();
            for size in [
                Vec2::new(1600., 900.),
                Vec2::new(960., 540.),
                Vec2::new(640., 360.),
                Vec2::new(1440., 900.),
                Vec2::new(1500., 720.),
            ] {
                let center = size * 0.5;
                let k = scale(size);
                for (area, a) in &scene.targets {
                    let p = (area.center() - DESIGN * 0.5) * k + center;
                    assert!(p.cmpge(Vec2::ZERO).all() && p.cmplt(size).all());
                    assert_eq!(scene.hit(design_point(size, p)), Some(*a));
                }
                assert_eq!(scene.hit(design_point(size, Vec2::ZERO)), None);
            }
            assert!(scene.has(action));
            assert!(game.accept(action));
        }
    }
    #[test]
    fn history_never_jumps_ahead_or_changes_the_result() {
        let mut game = Game::new(28);
        for a in [Offer(5), Cell(4), Fight] {
            assert!(game.accept(a));
        }
        let t = game.run.battle.clone().unwrap();
        for a in [Jump(1), Continue, Review, Back] {
            assert!(!game.accept(a));
        }
        for a in [
            Advance,
            Pause,
            Back,
            Jump(1),
            Skip,
            Review,
            Pause,
            Advance,
            Advance,
            Advance,
        ] {
            assert!(game.accept(a));
        }
        assert_eq!(game.run.battle.as_ref(), Some(&t));
        assert!(game.accept(Continue));
        assert!(!game.accept(Continue));
        assert_eq!(game.run.record, [0, 0, 1]);
    }

    #[test]
    fn second_continue_click_without_mouse_motion_cannot_fight_again() {
        use bevy::{
            input::{ButtonState, mouse::MouseButtonInput},
            window::CursorMoved,
        };
        let mut app = App::new();
        app.insert_resource(Game::new(28))
            .insert_resource(Journal::new(28))
            .init_resource::<DisplayState>()
            .init_resource::<Motion>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<WindowEvent>()
            .add_systems(Update, input);
        let window = app
            .world_mut()
            .spawn(Window {
                resolution: WindowResolution::new(1920, 1080),
                focused: true,
                ..default()
            })
            .id();
        for action in [
            Some(Action::Fight),
            Some(Action::Skip),
            Some(Action::Continue),
            None,
        ] {
            let scene = app.world().resource::<Game>().view();
            let pos = action.map(|a| scene.targets.iter().find(|t| t.1 == a).unwrap().0.center());
            let w = app.world_mut();
            w.resource_mut::<DisplayState>().scene = scene;
            if let Some(pos) = pos {
                w.entity_mut(window)
                    .get_mut::<Window>()
                    .unwrap()
                    .set_cursor_position(Some(pos));
                w.write_message(WindowEvent::CursorMoved(CursorMoved {
                    position: pos,
                    window,
                    delta: None,
                }));
                app.update();
            }
            for state in [ButtonState::Pressed, ButtonState::Released] {
                let w = app.world_mut();
                let button = MouseButton::Left;
                let mut buttons = w.resource_mut::<ButtonInput<MouseButton>>();
                buttons.clear();
                if state.is_pressed() {
                    buttons.press(button);
                } else {
                    buttons.release(button);
                }
                w.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                    state,
                    button,
                    window,
                }));
                app.update();
            }
        }
        let run = &app.world().resource::<Game>().run;
        assert_eq!(run.round, 2);
        assert!(run.battle.is_none());
        std::fs::remove_file(&app.world().resource::<Journal>().path).unwrap();
    }
}
