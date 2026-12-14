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
    pending: Vec<PathBuf>,
    burst_next: usize,
    burst_last_frame: u32,
    motion_captured: usize,
    started: Instant,
    size: Vec2,
}
impl Walk {
    pub fn new(dir: PathBuf, size: Vec2) -> Self {
        std::fs::create_dir_all(dir.join("motion")).expect("create walk output");
        Self {
            dir,
            size,
            step: 0,
            frames: 0,
            pending: Vec::new(),
            burst_next: 0,
            burst_last_frame: 0,
            motion_captured: 0,
            started: Instant::now(),
        }
    }
}

fn burst_samples(name: &str) -> &'static [f32] {
    match name {
        "bought" | "moved" | "fused" | "fight" => &[0.20, 0.50, 0.80],
        "tick" | "settled" => &[0.15, 0.38, 0.62, 0.86],
        _ => &[],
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
    walk.pending.retain(|path| !path.is_file());
    if !walk.pending.is_empty() && walk.frames == 0 {
        return;
    }
    walk.frames += 1;
    // macOS may reduce the initial content size to accommodate a title bar.
    // Fit again after creation so the walkthrough also exercises live resizing.
    if walk.step == 0 && walk.frames == 8 {
        window.resolution.set(walk.size.x, walk.size.y);
    }
    let trigger = if walk.step == 0 { 30 } else { 5 };
    if walk.frames < trigger {
        return;
    }
    let Some((input, name)) = steps().into_iter().nth(walk.step) else {
        if !walk.pending.is_empty() {
            return;
        }
        replay(&log.path).expect("playtest replay");
        println!(
            "chain_walk_ok {}x{} logical={}x{} scale={} motion={} {}",
            window.physical_width(),
            window.physical_height(),
            window.width() as u32,
            window.height() as u32,
            window.scale_factor(),
            walk.motion_captured,
            log.path.display()
        );
        std::process::exit(0);
    };
    if walk.frames == trigger {
        perform(&mut g, &mut log, input, name);
        walk.burst_next = 0;
        walk.burst_last_frame = trigger;
        return;
    }
    let samples = burst_samples(name);
    if walk.burst_next < samples.len() {
        let duration = (motion.until - motion.start).max(0.);
        if duration > 0.01 {
            let target = motion.start + duration * samples[walk.burst_next];
            if time.elapsed_secs() >= target && walk.frames > walk.burst_last_frame {
                let path = walk
                    .dir
                    .join("motion")
                    .join(format!("{name}-{:02}.png", walk.burst_next + 1));
                if path.exists() {
                    std::fs::remove_file(&path).unwrap();
                }
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
                walk.pending.push(path);
                walk.burst_next += 1;
                walk.burst_last_frame = walk.frames;
                walk.motion_captured += 1;
                return;
            }
        } else {
            walk.burst_next = samples.len();
        }
    }
    let settle = if walk.step == 0 { 36 } else { 10 };
    if time.elapsed_secs() < motion.until + 0.04
        || walk.frames < settle
        || walk.burst_next < samples.len()
        || !walk.pending.is_empty()
    {
        return;
    }
    if let Some(label) = name.strip_prefix("motion:") {
        let path = walk.dir.join("motion").join(format!("{label}.png"));
        if path.exists() {
            std::fs::remove_file(&path).unwrap();
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        walk.pending.push(path);
        walk.motion_captured += 1;
    } else if !name.is_empty() {
        let path = walk.dir.join(format!("{:02}-{name}.png", walk.step));
        if path.exists() {
            std::fs::remove_file(&path).unwrap();
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        walk.pending.push(path);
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
