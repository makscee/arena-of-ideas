use super::*;
use crate::chains::walk::Input;
use bevy::prelude::KeyCode;

pub(crate) fn steps() -> Vec<(Input, &'static str)> {
    use Action::*;
    use Input::*;
    vec![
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
pub(crate) fn check(g: &Game, name: &str) {
    match name {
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
        _ => {}
    }
}
