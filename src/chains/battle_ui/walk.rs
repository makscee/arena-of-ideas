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
        (Click(Battle(Control::Inspect(0, 4))), "inspect"),
        (Key(KeyCode::Escape), ""),
        (Click(Battle(Control::Open(Panel::Details(0)))), "effects"),
        (Click(Battle(Control::Open(Panel::Original))), "original"),
        (Click(Close), ""),
        (Click(Jump(0)), "scrub0"),
        (Click(Jump(1)), "scrub1"),
        (Click(Skip), "verdict"),
        (Click(Battle(Control::KeyPlay)), "oak"),
        (Click(Step), "settled"),
        (Click(Battle(Control::ShowVerdict)), "result"),
        (Click(Continue), "shop2"),
    ]
}

pub(crate) fn check(g: &Game, name: &str) {
    match name {
        "fight" => {
            let mut rival = [None; 12];
            rival[4] = Some(Card::new(Id::Scout, Direction::Right));
            rival[5] = Some(Card::new(Id::Oak, Direction::Down));
            assert_eq!(g.run.battle.as_ref().unwrap().initial[1].board, rival);
        }
        "fast" => assert_eq!(g.playback.speed, Speed::Fast),
        "inspect" => {
            let scene = g.view();
            let zoom = scene.zoom_card.as_ref().expect("3D inspect card open");
            assert_eq!(zoom.card.id, Id::Well);
            assert_eq!(zoom.card.donor, Some(Id::Bolt));
        }
        "effects" => {
            let t = g.run.battle.as_ref().unwrap();
            let rows = log::details(t, g.playback.cursor, g.run.round);
            assert!(rows.iter().any(|r| r.contains("You")));
            assert!(rows.iter().any(|r| r.contains("Rival")));
            assert!(
                rows.iter()
                    .all(|r| !r.contains("Left") && !r.contains("Right"))
            );
        }
        "original" => assert_eq!(g.view().targets.len(), 1),
        "oak" => {
            assert_eq!(g.playback.cursor, 2);
            let tick = &g.run.battle.as_ref().unwrap().ticks[1];
            assert_eq!(tick.actors, [None, Some(5)]);
            assert_eq!(tick.after[1].shield, 6);
            assert!(g.view().beams.iter().any(|b| b.kind == BeamKind::Buff));
        }
        "paused" => assert!(g.playback.paused),
        "tick" | "scrub1" => {
            assert_eq!(g.playback.cursor, 1);
            let s = g.run.battle.as_ref().unwrap().at(1)[0];
            assert_eq!((s.mana, s.damage), (1, 3));
            let scene = g.view();
            assert!(scene.beams.iter().any(|b| b.kind == BeamKind::Damage));
            assert!(!scene.deltas.is_empty());
        }
        "scrub0" => assert_eq!(g.playback.cursor, 0),
        "settled" => {
            let t = g.run.battle.as_ref().unwrap();
            assert_eq!(g.playback.cursor, t.ticks.len());
            assert_eq!(g.playback.panel, Some(Panel::Boards));
            let scene = g.view();
            assert!(
                scene
                    .beams
                    .iter()
                    .any(|b| b.kind == BeamKind::SettlementShield)
            );
            assert!(
                scene
                    .beams
                    .iter()
                    .any(|b| b.kind == BeamKind::SettlementScore)
            );
            assert!(scene.has(Action::Battle(Control::ShowVerdict)));
            assert!(scene.has(Action::Continue));
        }
        "verdict" | "result" => {
            let t = g.run.battle.as_ref().unwrap();
            assert_eq!(g.playback.cursor, t.ticks.len());
            assert_eq!(g.playback.panel, None);
            assert_eq!(log::raw(t.ticks.last().unwrap()), [3, 1]);
            assert_eq!(log::key_play(t).unwrap().source.id, Id::Oak);
            let [you, rival] = t.end();
            assert_eq!((you.score, you.mana, you.blocked), (0, 1, 0));
            assert_eq!(
                (rival.score, rival.mana, rival.blocked, rival.shield),
                (1, 1, 3, 3)
            );
            let scene = g.view();
            assert!(scene.has(Action::Continue));
            assert!(scene.has(Action::Battle(Control::Open(Panel::Boards))));
            assert!(scene.has(Action::Battle(Control::KeyPlay)));
        }
        _ => {}
    }
}
