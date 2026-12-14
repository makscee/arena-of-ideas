use super::{Command::*, Direction::*, Id::*, *};
fn buy(slot: usize, at: usize) -> Command {
    Buy {
        slot,
        at,
        dir: Right,
    }
}
fn opening() -> Run {
    let mut r = Run::new(28);
    assert_eq!(
        r.shop.offers,
        [Bolt, Barrier, Dynamo, Teacher, Well, Scout].map(Some)
    );
    assert!(r.accept(buy(4, 4)));
    assert!(r.accept(buy(0, 5)));
    r
}
#[test]
fn round_trip() {
    let mut r = opening();
    let before = r.shop.clone();
    let cmd = Infuse {
        receiver: 4,
        donor: 5,
    };
    let (new, t) = r.preview(cmd).unwrap();
    assert_eq!(r.shop, before);
    assert!(r.accept(cmd));
    assert_eq!(r.shop, new);
    assert!(r.accept(Undo));
    assert_eq!(r.shop, before);
    assert!(r.accept(cmd));
    assert!(r.accept(Fight));
    assert!(!r.accept(Undo));
    let actual = r.battle.as_ref().unwrap();
    assert_eq!(
        actual.end().map(|s| (s.score, s.mana, s.blocked)),
        [(0, 1, 0), (1, 1, 3)]
    );
    assert_eq!(t, duel([new.board, [None; 12]], 1));
    assert_eq!((t.end()[0].score, t.end()[0].mana), (3, 1));
    assert!(r.accept(Continue));
    assert!(!r.accept(Continue));
    assert_eq!((r.round, r.shop.gold, r.record), (2, 6, [0, 0, 1]));
    assert_eq!(r.shop.board, new.board);
    assert!(r.shop.infuse);
}
#[test]
fn reverse_and_curse() {
    let mut r = opening();
    assert!(r.accept(Infuse {
        receiver: 5,
        donor: 4
    }));
    assert!(r.accept(Move(5, 4)));
    let t = duel([r.shop.board, [None; 12]], 1);
    assert_eq!((t.end()[0].score, t.end()[0].mana), (0, 2));
    assert_eq!(t.ticks[0].events[0].effect, Effect::MissingMana(1));
    let mut foe = [None; 12];
    foe[4] = Some(Card {
        value: 2,
        ..Card::new(Curse, Up)
    });
    let mut r = opening();
    assert!(r.accept(Infuse {
        receiver: 4,
        donor: 5
    }));
    let t = duel([r.shop.board, foe], 1);
    assert_eq!((t.end()[0].score, t.end()[0].mana), (0, 0));
    assert_eq!(
        t.ticks[0].events[0].target,
        Some(Target { side: 0, cell: 4 })
    );
    assert_eq!(r.shop.board[4].unwrap().value, 2);
    let t = duel([foe, foe], 1);
    for s in t.end() {
        assert_eq!(s.board[4].unwrap().value, 0);
    }
}
#[test]
fn branch_aura_and_block() {
    let mut b = [None; 12];
    for (i, id, d) in [
        (4, Fork, Up),
        (0, Well, Right),
        (5, Bolt, Up),
        (1, Scout, Left),
        (11, Weaver, Up),
    ] {
        b[i] = Some(Card::new(id, d))
    }
    let mut o = [None; 12];
    for (i, id) in [(4, Scout), (5, Well), (6, Barrier)] {
        o[i] = Some(Card::new(id, Right))
    }
    let t = duel([b, o], 1);
    assert_eq!(
        t.ticks
            .iter()
            .filter_map(|t| t.actors[0])
            .collect::<Vec<_>>(),
        [4, 0, 5, 1]
    );
    assert_eq!(t.auras[0].at.cell, 11);
    assert_eq!(
        (
            t.end()[0].charge,
            t.end()[0].score,
            t.end()[1].blocked,
            t.end()[1].shield
        ),
        (2, 0, 3, 1)
    );
    let u = duel([o, b], 1);
    assert_eq!(u.end(), [t.end()[1], t.end()[0]]);
    for pair in t.ticks.windows(2) {
        assert_eq!(pair[0].after, pair[1].before);
    }
}
#[test]
fn rejected_inputs_and_sell_undo() {
    let mut r = Run::new(28);
    for c in [buy(6, 0), buy(1, 12), Sell(12), Move(20, 0), Undo, Continue] {
        assert!(!r.accept(c));
    }
    assert!(r.accept(buy(2, 0)));
    assert!(!r.accept(buy(3, 0)));
    assert!(r.accept(buy(3, 4)));
    let s = r.shop.clone();
    assert!(r.accept(Sell(4)));
    assert_eq!(r.shop.board[0].unwrap().value, 4);
    assert_eq!(r.shop.gold, 1);
    assert!(r.accept(Undo));
    assert_eq!(r.shop, s);
}
#[test]
fn trial_ranks() {
    assert_eq!(offers(28, 1), [Bolt, Barrier, Dynamo, Teacher, Well, Scout]);
    assert_eq!(
        offers(28, 2),
        [Scout, Ember, Blacksmith, Nova, Discharge, Oak]
    );
    assert_eq!(
        offers(28, 3),
        [Wildfire, Teacher, Shunt, Nova, Finale, Spark]
    );
    assert_eq!(offers(28, 4), [Dynamo, Bolt, Oak, Blacksmith, Squire, Well]);
    assert_eq!(
        offers(28, 5),
        [Equalizer, Weaver, Nova, Flint, Parasite, Echo]
    );
    assert_eq!(
        offers(28, 6),
        [Thief, Finale, Spark, Parasite, Flint, SunMirror]
    );
    assert_eq!(
        offers(28, 7),
        [Guardian, Curse, Echo, Orchard, Axis, Teacher]
    );
    assert_eq!(
        offers(28, 8),
        [Ember, Vine, SunMirror, Storm, Investor, Equalizer]
    );
    assert_eq!(
        offers(4294967295, 1),
        [Blacksmith, Oak, Nova, Flint, Monument, Banner]
    );
    assert_eq!(
        offers(4294967295, 2),
        [Dynamo, Discharge, Teacher, Banner, Blacksmith, Barrier]
    );
    assert_eq!(
        offers(4294967295, 3),
        [Barrier, Orchard, Banner, Ember, Blacksmith, Vine]
    );
    assert_eq!(
        offers(4294967295, 4),
        [Curse, Seed, Blacksmith, Hollow, Reckless, Discharge]
    );
    assert_eq!(
        offers(4294967295, 5),
        [Teacher, Vine, Shunt, Sculptor, Pact, Scout]
    );
    assert_eq!(
        offers(4294967295, 6),
        [Weaver, Tribute, Thief, Echo, Finale, Seed]
    );
    assert_eq!(
        offers(4294967295, 7),
        [Discharge, Breaker, Bolt, Blacksmith, Equalizer, Eclipse]
    );
    assert_eq!(
        offers(4294967295, 8),
        [Blacksmith, Dynamo, Pact, Banner, Squire, Vine]
    );
}
