use super::{
    app::{Action, Game},
    journal::{Journal, replay},
    render::Scene,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use std::{path::PathBuf, time::Instant};

#[derive(Resource)]
pub struct Walk {
    dir: PathBuf,
    step: usize,
    frames: u32,
    pending: Option<PathBuf>,
    started: Instant,
    size: Vec2,
}
impl Walk {
    pub fn new(dir: PathBuf, size: Vec2) -> Self {
        std::fs::create_dir_all(&dir).expect("create walk output");
        Self {
            dir,
            size,
            step: 0,
            frames: 0,
            pending: None,
            started: Instant::now(),
        }
    }
}

pub(super) enum Input {
    Click(Action),
    Pointer { at: Vec2, down: bool, up: bool },
    Key(KeyCode),
    Check,
}
fn steps() -> Vec<(Input, &'static str)> {
    let mut route = super::shop_ui::walk::steps();
    route.extend(super::battle_ui::walk::steps());
    route
}
fn click(scene: &Scene, a: Action) -> Action {
    let target = scene
        .targets
        .iter()
        .find(|t| t.1 == a)
        .unwrap_or_else(|| panic!("missing {a:?}"));
    let hit = scene.hit(target.0.center()).unwrap();
    assert_eq!(hit, a);
    hit
}
fn perform(g: &mut Game, log: &mut Journal, input: Input, name: &str) {
    use Action::*;
    let scene = g.view();
    let action = match input {
        Input::Click(a) => Some(click(&scene, a)),
        Input::Key(k) => g.key(k, false, &scene),
        Input::Pointer { at, down, up } => super::shop_ui::pointer(g, &scene, Some(at), down, up),
        Input::Check => None,
    };
    if let Some(a) = action {
        assert!(log.apply(g, a), "rejected {a:?}")
    }
    if name == "shop2" {
        assert!(!log.apply(g, Continue));
    }
    if g.run.battle.is_some() {
        super::battle_ui::walk::check(g, name)
    } else {
        super::shop_ui::walk::check(g, name)
    }
}

pub fn drive(
    mut commands: Commands,
    mut walk: ResMut<Walk>,
    mut g: ResMut<Game>,
    mut log: ResMut<Journal>,
    mut window: Single<&mut Window>,
    time: Res<Time>,
    motion: Res<super::render::Motion>,
) {
    assert!(
        walk.started.elapsed().as_secs() < 60,
        "chain walk timed out at {}",
        walk.step
    );
    if let Some(path) = &walk.pending {
        if !path.is_file() {
            return;
        }
        walk.pending = None;
    }
    walk.frames += 1;
    // macOS may reduce the initial content size to accommodate a title bar.
    // Fit again after creation so the walkthrough also exercises live resizing.
    if walk.step == 0 && walk.frames == 8 {
        window.resolution.set(walk.size.x, walk.size.y);
    }
    if walk.frames < if walk.step == 0 { 30 } else { 5 } {
        return;
    }
    let Some((input, name)) = steps().into_iter().nth(walk.step) else {
        replay(&log.path).expect("playtest replay");
        println!(
            "chain_walk_ok {}x{} scale={} {}",
            window.physical_width(),
            window.physical_height(),
            window.scale_factor(),
            log.path.display()
        );
        std::process::exit(0);
    };
    if walk.frames == if walk.step == 0 { 30 } else { 5 } {
        perform(&mut g, &mut log, input, name);
        return;
    }
    if time.elapsed_secs() < motion.until + 0.04
        || walk.frames < if walk.step == 0 { 36 } else { 10 }
    {
        return;
    }
    if !name.is_empty() {
        let path = walk.dir.join(format!("{:02}-{name}.png", walk.step));
        if path.exists() {
            std::fs::remove_file(&path).unwrap();
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        walk.pending = Some(path);
    }
    walk.step += 1;
    walk.frames = 0;
}

#[test]
fn replay_route_and_detect_divergence() {
    let mut g = Game::new(28);
    let mut log = Journal::new(28);
    for (input, name) in steps() {
        perform(&mut g, &mut log, input, name)
    }
    replay(&log.path).unwrap();
    let data = std::fs::read_to_string(&log.path)
        .unwrap()
        .replacen("28,", "29,", 1);
    std::fs::write(&log.path, data).unwrap();
    assert!(replay(&log.path).is_err());
    std::fs::remove_file(log.path).unwrap();
}
