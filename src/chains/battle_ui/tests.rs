use super::*;
use crate::chains::{
    app::design_point,
    journal::{Journal, replay},
};
use Action::*;
use Control::{KeyPlay, Open, Restart};
use bevy::prelude::Vec2;

fn opening() -> Game {
    let mut g = Game::new(28);
    for a in [
        Offer(4),
        Cell(4),
        Confirm,
        Offer(0),
        Cell(5),
        Confirm,
        Infuse,
        Cell(4),
        Cell(5),
        Confirm,
        Fight,
    ] {
        assert!(g.accept(a));
    }
    g
}

#[test]
fn verdict_preserves_raw_hit() {
    let mut g = opening();
    let t = g.run.battle.clone().unwrap();
    assert!(g.accept(Skip));
    let end = g.view();
    let tick = t.ticks.last().unwrap();
    assert_eq!(log::raw(tick), [3, 1]);
    assert_eq!(log::summary(tick, 1), "Blocked 3 of 3   ·   +1 score");
    let key = log::key_play(&t).unwrap();
    assert_eq!(
        (key.source.id, key.source.at, key.effect),
        (Id::Oak, Target { side: 1, cell: 5 }, Effect::Shield(6))
    );
    assert!(g.accept(Battle(KeyPlay)));
    assert_eq!(g.playback.cursor, 2);
    assert_eq!(t.at(2)[1].shield, 6);
    assert!(g.accept(Step));
    assert!(g.view() == end);
    assert_eq!(g.run.battle.as_ref(), Some(&t));
    assert!(g.accept(Continue));
    assert!(!g.accept(Continue));
    assert_eq!(g.run.record, [0, 0, 1]);
}

#[test]
fn no_future_event_score_or_length_in_opening_or_rewind() {
    let mut g = opening();
    for a in [
        Jump(1),
        Review,
        Battle(KeyPlay),
        Battle(Open(Panel::History(1))),
        Battle(Restart(17)),
    ] {
        assert!(!g.accept(a));
    }
    let mut other = opening();
    let t = other.run.battle.as_mut().unwrap();
    t.ticks[1].events.clear();
    t.ticks[2].after[0].score = 123;
    t.ticks.push(t.ticks[2].clone());
    other.run.record = [1, 0, 0];
    for action in [
        Pause,
        Step,
        Back,
        Battle(Open(Panel::History(0))),
        Jump(1),
        Battle(Open(Panel::Details(0))),
    ] {
        assert!(g.view() == other.view());
        assert!(g.accept(action) && other.accept(action));
    }
    assert!(g.view() == other.view());
}

fn targets(g: &Game) {
    let scene = g.view();
    for (area, a) in &scene.targets {
        assert!(area.2 >= 36. && area.3 >= 36.);
        for size in [
            Vec2::new(640., 360.),
            Vec2::new(960., 540.),
            Vec2::new(1440., 900.),
        ] {
            let at = size * 0.5 + (area.center() - DESIGN * 0.5) * (size / DESIGN).min_element();
            assert!(at.cmpge(Vec2::ZERO).all() && at.cmplt(size).all());
            assert_eq!(scene.hit(design_point(size, at)), Some(*a));
        }
    }
}

#[test]
fn dense_sources_history_focus_and_modal_isolation() {
    let mut g = opening();
    let mut board = [None; 12];
    for (i, c) in board.iter_mut().enumerate() {
        let id = [
            Id::Eclipse,
            Id::Weaver,
            Id::Axis,
            Id::Overheat,
            Id::Tribute,
            Id::Pact,
            Id::SunMirror,
            Id::Echo,
            Id::Abundance,
        ][i % 9];
        *c = Card::new(id, Direction::Right).fuse(Card::new(Id::Roots, Direction::Right));
    }
    g.run.battle = Some(duel([board, board], 8));
    g.run.round = 8;
    let original = g.run.battle.clone().unwrap();
    assert!(original.ticks.len() > 10);
    for panel in [Panel::Original, Panel::Details(0), Panel::History(0)] {
        let open = Battle(Open(panel));
        g.focus = Some(open);
        assert!(g.accept(open));
        assert_eq!(g.focus, Some(Close));
        assert!(g.playback.paused);
        targets(&g);
        for a in [
            Continue,
            Advance,
            Pause,
            Skip,
            Step,
            Back,
            Battle(KeyPlay),
            Battle(Restart(3)),
        ] {
            assert!(!g.accept(a));
        }
        if panel == Panel::Details(0) {
            assert!(g.accept(Battle(Open(Panel::Details(1)))));
            assert!(g.accept(Battle(Open(Panel::Details(2)))));
            assert!(!g.accept(Battle(Open(Panel::Details(3)))));
        }
        assert!(g.accept(Cancel));
        assert_eq!(g.focus, Some(open));
    }
    assert!(g.accept(Skip));
    targets(&g);
    assert!(g.accept(log::history(&g.playback)));
    assert!(g.accept(Battle(Open(Panel::History(0)))));
    targets(&g);
    assert!(g.accept(Jump(1)));
    assert_eq!(g.playback.cursor, 1);
    assert_eq!(g.run.battle.unwrap(), original);
}

#[test]
fn auto_fast_step_and_skip_reach_identical_snapshots() {
    let mut g = opening();
    let t = g.run.battle.clone().unwrap();
    let mut manual = opening();
    let base = duration(&t, &g.playback);
    assert!(g.accept(Battle(Control::Speed)));
    assert_eq!(duration(&t, &g.playback), base / 2.);
    for (j, tick) in t.ticks.iter().enumerate() {
        assert!(g.accept(Advance));
        assert!(manual.accept(Step));
        assert_eq!(g.playback.cursor, j + 1);
        assert_eq!(t.at(g.playback.cursor), tick.after);
        for game in [&g, &manual] {
            targets(game);
        }
    }
    assert!(!g.accept(Advance));
    assert!(g.accept(Review));
    assert!(g.accept(Skip));
    assert_eq!(g.run.battle.unwrap(), t);
    assert_eq!(g.run.record, manual.run.record);
}

#[test]
fn zero_visits_and_targeted_misses() {
    let mut g = opening();
    let empty = duel([[None; 12]; 2], 8);
    assert!(log::key_play(&empty).is_none());
    g.run.battle = Some(empty);
    g.run.round = 8;
    for _ in 0..3 {
        assert!(g.accept(Step));
        targets(&g);
    }
    assert!(!g.view().has(Battle(KeyPlay)));
    let mut board = [None; 12];
    board[4] = Card::new(Id::Curse, Direction::Right).fuse(Card::new(Id::Bolt, Direction::Right));
    let miss = duel([board, [None; 12]], 1);
    assert!(log::event(&miss.ticks[0].events[0]).contains("no opposing actor"));
    assert!(log::event(&miss.ticks[0].events[1]).contains("needs 1 Mana"));
    let hit = duel([board, board], 1);
    assert!(log::event(&hit.ticks[0].events[0]).contains("opposing A2"));
}

#[test]
fn both_restart_paths_replay_from_the_journal_without_resealing() {
    for same in [true, false] {
        let mut g = Game::new(28);
        let mut journal = Journal::new(28);
        for round in 1..=8 {
            assert!(journal.apply(&mut g, Fight));
            let record = g.run.record;
            for a in [Skip, Review, Step, Back, Skip] {
                assert!(journal.apply(&mut g, a));
            }
            assert_eq!(g.run.record, record);
            assert_eq!(record.iter().sum::<u8>(), round);
            if round < 8 {
                assert!(journal.apply(&mut g, Continue));
            }
        }
        assert!(!journal.apply(&mut g, Continue));
        let seed = if same { 28 } else { g.next_seed };
        let action = Battle(Restart(seed));
        assert!(g.view().has(action));
        assert!(journal.apply(&mut g, action));
        assert!(!journal.apply(&mut g, action));
        assert_eq!(g.run.record, [0; 3]);
        assert_eq!(g.run.shop, crate::chains::model::Shop::first(seed));
        assert_eq!(g.run.champion, opponent(seed, 8));
        replay(&journal.path).unwrap();
        std::fs::remove_file(journal.path).unwrap();
    }
}

#[test]
fn decisive_block_can_spend_shield_from_a_previous_chain() {
    let mut left = [None; 12];
    let mut right = [None; 12];
    left[4] = Some(Card::new(Id::Guardian, Direction::Left));
    left[3] = Some(Card::new(Id::Scout, Direction::Up));
    right[3] = Some(Card::new(Id::Spark, Direction::Up));
    let t = duel([left, right], 5);
    assert_eq!(t.end().map(|side| side.score), [1, 0]);
    let play = log::key_play(&t).unwrap();
    assert_eq!((play.cursor, play.source.id), (1, Id::Guardian));
    let second = t
        .ticks
        .iter()
        .find(|step| step.chain == 2 && step.settlement())
        .unwrap();
    assert_eq!(log::raw(second), [1, 2]);
    assert_eq!(log::summary(second, 0), "Blocked 2 of 2   ·   +1 score");
    let empty = t.ticks.last().unwrap();
    assert_eq!(log::raw(empty), [0, 0]);
    assert!(log::summary(empty, 0).starts_with("D3 empty"));
}

#[test]
fn compact_effects_keep_the_whole_fused_payoff() {
    let t = opening().run.battle.unwrap();
    let line = log::summary(&t.ticks[0], 0);
    assert!(line.contains("Well +2 Mana"));
    assert!(line.contains("Bolt −1 Mana"));
    assert!(line.contains("Bolt 3 damage"));
}

#[test]
fn sources_use_the_value_at_the_time_of_the_bonus() {
    let mut board = [None; 12];
    board[4] = Card::new(Id::Well, Direction::Right).fuse(Card::new(Id::Bolt, Direction::Right));
    board[2] = Some(Card::new(Id::Weaver, Direction::Up));
    board[3] = Some(Card::new(Id::Abundance, Direction::Up));
    let t = duel([board, [None; 12]], 8);
    let rows = log::details(&t, 0);
    assert!(rows[0].contains("C1 Weaver") && rows[0].contains("+3 Charge"));
    assert!(rows[1].contains("D1 Abundance") && rows[1].contains("+1."));
    assert_eq!(t.at(1)[0].charge, 6);
}
