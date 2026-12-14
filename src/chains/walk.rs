use super::model::Command;
use super::{
    app::{Action, Choice, Game},
    journal::{Journal, replay},
    model::*,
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

enum Input {
    Click(Action),
    Key(KeyCode),
    Check,
}
fn steps() -> Vec<(Input, &'static str)> {
    use Action::*;
    use Input::*;
    vec![
        (Check, "shop"),
        (Key(KeyCode::Tab), "focus"),
        (Click(Peek), "champion"),
        (Key(KeyCode::Escape), "closed"),
        (Click(Offer(4)), "well"),
        (Click(Cell(4)), "aim"),
        (Key(KeyCode::ArrowRight), "right"),
        (Key(KeyCode::Enter), "bought"),
        (Click(Offer(0)), "bolt"),
        (Click(Cell(5)), "second"),
        (Click(Confirm), "pair"),
        (Click(Infuse), "infuse"),
        (Click(Cell(4)), "receiver"),
        (Click(Cell(5)), "preview"),
        (Click(Reverse), "reverse"),
        (Key(KeyCode::Escape), "cancel"),
        (Click(Infuse), ""),
        (Click(Cell(4)), ""),
        (Click(Cell(5)), ""),
        (Click(Confirm), "fused"),
        (Click(Fight), "fight"),
        (Key(KeyCode::Space), "paused"),
        (Click(Step), "tick"),
        (Click(Back), "back"),
        (Click(Jump(1)), "history"),
        (Click(Skip), "verdict"),
        (Click(Review), "review"),
        (Click(Skip), "result"),
        (Click(Continue), "shop2"),
    ]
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
        Input::Check => None,
    };
    if let Some(a) = action {
        assert!(log.apply(g, a), "rejected {a:?}")
    }
    let shop = &g.run.shop;
    match name {
        "shop" => {
            assert_eq!(shop.gold, 6);
            assert_eq!(
                shop.offers,
                [
                    Id::Bolt,
                    Id::Barrier,
                    Id::Dynamo,
                    Id::Teacher,
                    Id::Well,
                    Id::Scout
                ]
                .map(Some)
            );
        }
        "focus" => assert!(g.focus.is_some()),
        "champion" => {
            assert!(g.peek);
            assert_eq!(g.view().targets.len(), 1);
        }
        "closed" => assert!(!g.peek && g.focus.is_some()),
        "preview" | "reverse" => {
            let Choice::Pair(receiver, donor) = g.choice else {
                panic!("no pending fusion")
            };
            let (p, t) = g.run.preview(Command::Infuse { receiver, donor }).unwrap();
            assert_eq!(p.board[receiver].unwrap().value, 2);
            assert!(p.board[donor].is_none());
            assert_eq!(t.end()[0].score, if name == "preview" { 3 } else { 0 });
            assert!(shop.infuse);
        }
        "cancel" => assert!(g.choice == Choice::Idle && shop.infuse && shop.board[5].is_some()),
        "fused" => {
            assert_eq!(shop.gold, 0);
            assert_eq!(
                shop.board[4],
                Some(Card {
                    id: Id::Well,
                    dir: Direction::Right,
                    value: 2,
                    donor: Some(Id::Bolt)
                })
            );
            assert!(shop.board[5].is_none());
        }
        "fight" => assert!(g.run.battle.is_some()),
        "paused" => assert!(g.playback.paused),
        "tick" | "history" => {
            assert_eq!(g.playback.cursor, 1);
            let s = g.run.battle.as_ref().unwrap().at(1)[0];
            assert_eq!((s.mana, s.damage), (1, 3));
        }
        "back" | "review" => assert_eq!(g.playback.cursor, 0),
        "verdict" | "result" => {
            let t = g.run.battle.as_ref().unwrap();
            assert_eq!(g.playback.cursor, t.ticks.len());
            assert_eq!((t.end()[0].score, t.end()[0].mana), (3, 1));
        }
        "shop2" => {
            assert!(!log.apply(g, Continue));
            assert!(g.run.battle.is_none());
            assert_eq!(g.run.round, 2);
            assert_eq!(g.run.shop.gold, 6);
            assert_eq!(g.run.shop.board.iter().flatten().count(), 1);
            assert_eq!(g.run.shop.board[4].unwrap().donor, Some(Id::Bolt));
            assert_eq!(g.run.record, [1, 0, 0]);
        }
        _ => {}
    }
}

pub fn drive(
    mut commands: Commands,
    mut walk: ResMut<Walk>,
    mut g: ResMut<Game>,
    mut log: ResMut<Journal>,
    mut window: Single<&mut Window>,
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
    if walk.frames < if walk.step == 0 { 36 } else { 10 } {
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
