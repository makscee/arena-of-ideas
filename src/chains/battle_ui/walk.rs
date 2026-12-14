use super::*;
use crate::chains::walk::Input;
use bevy::prelude::KeyCode;

pub(crate) fn steps() -> Vec<(Input, &'static str)> {
    use Action::*;
    use Input::*;
    vec![
        (Click(Fight), "fight"),
        (Key(KeyCode::Space), "paused"),
        (Click(Battle(Control::Speed)), "fast"),
        (Click(Battle(Control::Open(Panel::Details(0)))), "sources"),
        (Key(KeyCode::Escape), "resume"),
        (Click(Step), "tick"),
        (Click(Battle(Control::Open(Panel::Details(0)))), "effects"),
        (Click(Close), ""),
        (Click(Battle(Control::Open(Panel::Original))), "original"),
        (Click(Close), ""),
        (Click(Back), "back"),
        (Click(Battle(Control::Open(Panel::History(0)))), "log"),
        (Click(Jump(1)), "history"),
        (Click(Skip), "verdict"),
        (Click(Battle(Control::KeyPlay)), "oak"),
        (Click(Step), "settled"),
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
        "fast" => assert_eq!(g.playback.speed, Speed::Fast),
        "log" => assert!(!g.view().has(Action::Jump(2))),
        "original" => assert_eq!(g.view().targets.len(), 1),
        "oak" => {
            assert_eq!(g.playback.cursor, 2);
            let tick = &g.run.battle.as_ref().unwrap().ticks[1];
            assert_eq!(tick.actors, [None, Some(5)]);
            assert_eq!(tick.after[1].shield, 6);
        }
        "paused" => assert!(g.playback.paused),
        "tick" | "history" => {
            assert_eq!(g.playback.cursor, 1);
            let s = g.run.battle.as_ref().unwrap().at(1)[0];
            assert_eq!((s.mana, s.damage), (1, 3));
        }
        "back" | "review" => assert_eq!(g.playback.cursor, 0),
        "verdict" | "result" | "settled" => {
            let t = g.run.battle.as_ref().unwrap();
            assert_eq!(g.playback.cursor, t.ticks.len());
            assert_eq!(log::raw(t.ticks.last().unwrap()), [3, 1]);
            assert_eq!(log::key_play(t).unwrap().source.id, Id::Oak);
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
