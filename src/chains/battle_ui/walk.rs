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
        "fight" => {
            let mut rival = [None; 12];
            rival[4] = Some(Card::new(Id::Scout, Direction::Right));
            rival[5] = Some(Card::new(Id::Oak, Direction::Right));
            assert_eq!(g.run.battle.as_ref().unwrap().initial[1].board, rival);
        }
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
            let [you, rival] = t.end();
            assert_eq!((you.score, you.mana, you.blocked), (0, 1, 0));
            assert_eq!(
                (rival.score, rival.mana, rival.blocked, rival.shield),
                (1, 1, 3, 3)
            );
        }
        _ => {}
    }
}
