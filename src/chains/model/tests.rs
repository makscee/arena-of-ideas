use super::{Command::*, Direction::*, Id::*, *};
fn buy(slot: usize, at: usize) -> Command {
    Buy { slot, at }
}
fn opening() -> Run {
    let mut r = Run::new(28);
    assert_eq!(
        r.shop.offers.map(|o| o.map(|o| o.id)),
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

fn row(ids: &[Id]) -> Board {
    let mut b = [None; 12];
    for (i, &id) in ids.iter().enumerate() {
        b[4 + i] = Some(Card::new(id, Right));
    }
    b
}
fn pair(a: Id, b: Id) -> Option<Card> {
    Card::new(a, Right).fuse(Card::new(b, Left))
}

#[test]
fn legal_ghost_commands_reproduce_every_board() {
    for index in 0..GHOST_COUNT {
        let h = ghost(index);
        let mut r = Run::new(h.seed);
        let champ = r.champion;
        let mut record = [0; 3];
        for (i, turn) in h.rounds.iter().enumerate() {
            assert_eq!(r.round as usize, i + 1);
            assert!(!r.can_undo());
            for &cmd in &turn.commands {
                assert!(r.accept(cmd), "{index}/{i}: {cmd:?}");
            }
            assert_eq!(r.shop, turn.pre_end);
            assert!(r.accept(Fight));
            let timeline = r.battle.as_ref().unwrap();
            let [a, b] = timeline.end();
            assert_eq!(timeline.initial[0].board, turn.board);
            assert_eq!(timeline.initial[1].board, opponent(h.seed, r.round));
            assert_eq!(r.champion, champ);
            let swap = duel([timeline.initial[1].board, turn.board], r.round);
            assert_eq!(swap.end(), [b, a]);
            record[if a.score > b.score {
                0
            } else if a.score == b.score {
                1
            } else {
                2
            }] += 1;
            assert_eq!(r.record, record);
            assert!(!r.accept(Fight) && !r.accept(Undo));
            if i == 7 {
                assert_eq!(r.battle.as_ref().unwrap().initial[1].board, champ);
                assert_eq!(r.crown(), Some(a.score.cmp(&b.score)));
                assert!(!r.accept(Continue));
            } else {
                assert!(r.crown().is_none());
                assert!(r.accept(Continue));
                assert!(!r.accept(Continue));
            }
        }
    }
}

#[test]
fn pinned_draws_and_preview_secrecy() {
    assert_eq!(
        [1, 2, 3, 4, 5, 6, 7, 8].map(|r| ghost_index(28, r)),
        [796, 86, 877, 89, 387, 362, 764, 981]
    );
    let mut expected_rival = row(&[Scout, Oak]);
    expected_rival[5].as_mut().unwrap().dir = Down;
    assert_eq!(opponent(28, 1), expected_rival);
    assert_eq!(
        Run::new(28).champion,
        pilot_history(71099, Policy::Spell).rounds[7].board
    );
    let mut a = Run::new(28);
    let mut b = Run::new(29);
    b.shop = a.shop.clone();
    assert_eq!(a.preview(buy(4, 4)), b.preview(buy(4, 4)));
    assert!(a.accept(buy(4, 4)));
    assert!(a.accept(Fight));
    let mut c = Run::new(28);
    assert!(c.accept(Fight));
    assert_eq!(a.battle.unwrap().initial[1], c.battle.unwrap().initial[1]);
    let mut tie = Run::new(28);
    for _ in 1..8 {
        assert!(tie.accept(Fight));
        assert!(tie.accept(Continue));
    }
    tie.champion = [None; 12];
    assert!(tie.accept(Fight));
    assert_eq!(tie.crown(), Some(std::cmp::Ordering::Equal));
}

#[test]
fn post_start_undo_restores_triggers_arrows_and_charge() {
    let mut r = Run::new(28);
    r.shop.board[0] = pair(Orchard, Orchard);
    r.shop.board[1] = pair(Investor, Investor);
    r.shop.board[8] = pair(Parasite, Alchemist);
    assert!(r.accept(Fight));
    assert!(r.accept(Continue));
    assert_eq!(r.shop.gold, 17);
    assert_eq!(r.shop.board[8].unwrap().value, 2);
    assert!(r.shop.board[4].is_none());
    r.shop.offers =
        [Sculptor, Teacher, Teacher, Seed, Spark, Barrier].map(|id| Some(Offer { id, dir: Right }));
    let snapshots = [
        buy(0, 4),
        buy(1, 5),
        buy(2, 6),
        Move(5, 6),
        Infuse {
            receiver: 5,
            donor: 6,
        },
        Sell(5),
    ]
    .map(|cmd| {
        let prior = r.shop.clone();
        let next = r.preview(cmd).unwrap().0;
        assert!(r.accept(cmd));
        assert_eq!(r.shop, next);
        prior
    });
    assert_eq!(r.shop.board[0].unwrap().dir, Down);
    assert_eq!(r.shop.board[0].unwrap().value, 3);
    assert_eq!(r.shop.board[1].unwrap().value, 3);
    assert!(!r.shop.infuse);
    for snapshot in snapshots.into_iter().rev() {
        assert!(r.accept(Undo));
        assert_eq!(r.shop, snapshot);
    }
    assert!(!r.accept(Undo));
}

#[test]
fn permanent_growth_and_battle_reset() {
    let mut r = Run::new(28);
    r.shop.board[0] = pair(Blacksmith, Blacksmith);
    r.shop.board[4] = pair(Seed, Ember);
    r.shop.board[11] = pair(Seed, Seed);
    let (_, t) = r.preview(buy(4, 5)).unwrap();
    assert_eq!(t.end()[0].score, 3);
    assert!(r.accept(buy(4, 5)));
    assert!(r.accept(Fight));
    assert_eq!(r.battle.as_ref().unwrap().end()[0].mana, 2);
    assert!(r.accept(Continue));
    assert_eq!(r.shop.board[4].unwrap().value, 4);
    assert_eq!(r.shop.board[11].unwrap().value, 3);
    assert!(r.accept(Fight));
    let start = r.battle.unwrap().initial[0];
    assert_eq!(
        (start.mana, start.shield, start.charge, start.score),
        (0, 0, 0, 0)
    );
    assert_eq!(start.board[4].unwrap().value, 6);
}

#[test]
fn quick_two_chains_and_source_snapshots() {
    let mut b = row(&[Weaver, Bolt, Eclipse]);
    b[4] = pair(Weaver, Scout);
    b[6] = Card::new(Eclipse, Down).fuse(Card::new(Spark, Up));
    b[3] = Some(Card::new(Well, Down));
    b[7] = Some(Card::new(Bolt, Left));
    let t = duel([b, [None; 12]], 3);
    let s = t.end()[0];
    assert_eq!(
        (
            s.score,
            s.mana,
            s.charge,
            s.board[4].unwrap().value,
            s.board[6].unwrap().value
        ),
        (10, 1, 3, 2, 4)
    );
    let weaves: Vec<_> = t
        .ticks
        .iter()
        .flat_map(|t| &t.events)
        .filter_map(|e| {
            e.source
                .filter(|s| s.id == Weaver)
                .map(|s| (s.value, e.target.unwrap().cell))
        })
        .collect();
    assert_eq!(weaves, [(1, 5), (2, 7)]);
}

#[test]
fn steals_breaks_and_costs_are_simultaneous() {
    let mut b = row(&[Thief, Scout]);
    b[4].as_mut().unwrap().value = 2;
    let other = row(&[Well, Bolt, Spark]);
    assert_eq!(duel([b, other], 1).end()[1].score, 2);
    b.swap(4, 5);
    assert_eq!(duel([b, other], 1).end()[1].score, 5);
    let mut a = row(&[Well]);
    a[4] = pair(Well, Thief);
    let mut z = row(&[Thief]);
    z[4] = pair(Thief, Thief);
    let t = duel([a, z], 1);
    assert_eq!(t.end().map(|s| s.mana), [0, 1]);
    assert_eq!(
        duel([row(&[Breaker]), row(&[Guardian])], 1).end()[0].score,
        2
    );
    let mut b = row(&[Nova]);
    b[4] = pair(Nova, Spark);
    let t = duel([b, [None; 12]], 1);
    assert_eq!(t.ticks[0].events[0].effect, Effect::MissingCharge(2));
    assert_eq!(t.end()[0].score, 2);
}

#[test]
fn route_gaps_roots_and_expiry() {
    let mut b = row(&[Well, Overdrive, Roots]);
    b[2] = Some(Card::new(Dynamo, Down));
    let t = duel([b, [None; 12]], 1);
    assert_eq!(t.end()[0].charge, 3);
    assert_eq!(
        t.ticks[1].events.last().unwrap().target,
        Some(Target { side: 0, cell: 6 })
    );
    b[4] = None;
    assert_eq!(duel([b, [None; 12]], 1).ticks.len(), 1);
    let mut b = row(&[Bridge]);
    b[7] = Some(Card::new(Spark, Left));
    assert_eq!(duel([b, [None; 12]], 1).end()[0].score, 2);
    b[4] = Some(Card::new(Spark, Left));
    assert_eq!(duel([b, [None; 12]], 1).ticks.len(), 2);
    let mut b = row(&[Banner, Ember]);
    b[3] = Some(Card::new(Guardian, Down));
    b[11] = Some(Card::new(Reckless, Up));
    let s = duel([b, [None; 12]], 5).end()[0];
    assert_eq!((s.score, s.board[5].unwrap().value), (6, 2));
    b[5] = Some(Card::new(Equalizer, Right));
    assert_eq!(duel([b, [None; 12]], 1).end()[0].board[5].unwrap().value, 4);
}

#[test]
fn fixed_and_stacking_effects() {
    let mut b = row(&[Dynamo, Discharge]);
    b[0] = pair(Overheat, Overheat);
    b[1] = pair(Echo, Echo);
    let s = duel([b, [None; 12]], 1).end()[0];
    assert_eq!((s.score, s.charge), (6, 3));
    let mut b = row(&[Well, Well, Barrier, Bolt]);
    b[0] = pair(Pact, Pact);
    b[1] = pair(Weaver, Weaver);
    let s = duel([b, [None; 12]], 1).end()[0];
    assert_eq!((s.score, s.mana, s.charge, s.shield), (5, 2, 24, 4));
    let mut b = row(&[Squire]);
    b[0] = Some(Card::new(Dynamo, Right));
    b[8] = Some(Card::new(Squire, Right));
    b[9] = pair(Abundance, Abundance);
    let t = duel([b, [None; 12]], 1);
    assert_eq!(t.start[0].board[4].unwrap().value, 5);
    assert_eq!(t.start[0].board[8].unwrap().value, 3);
}

#[test]
fn overflow_and_invalid_input_are_atomic() {
    let mut b = row(&[Dynamo, Dynamo]);
    b[4].as_mut().unwrap().value = u32::MAX;
    assert!(try_duel([b, [None; 12]], 1).is_none());
    assert!(try_duel([b, [None; 12]], 9).is_none());
    let mut r = Run::new(28);
    r.shop.board = b;
    let before = r.shop.clone();
    assert!(!r.accept(Fight));
    assert_eq!(r.shop, before);
    assert!(r.battle.is_none());
    r.shop.gold = u32::MAX;
    assert!(!r.accept(Sell(4)));
    assert!(r.shop.board[4].is_some());
    assert!(!r.can_undo());
    assert!(serde_json::from_str::<Command>(r#"{"Sell":-1}"#).is_err());
}

#[test]
fn pool_targets_survive_an_idle_opponent_and_cross_board_globals() {
    let mut a = row(&[Flint, Thief]);
    a[6] = pair(Curse, Breaker);
    let mut b = row(&[Well]);
    b[0] = Some(Card::new(Overheat, Right));
    let t = duel([a, b], 1);
    let heat = t.ticks[0]
        .events
        .iter()
        .find(|e| e.source.is_some_and(|s| s.id == Overheat))
        .unwrap();
    assert_eq!(heat.source.unwrap().at.side, 1);
    assert_eq!(heat.pool_target(), Some(0));
    assert_eq!(t.ticks[1].actors, [Some(5), None]);
    assert!(
        t.ticks[1]
            .events
            .iter()
            .any(|e| e.effect == Effect::StealMana(1)
                && e.pool_target() == Some(1)
                && e.target.is_none())
    );
    assert!(
        t.ticks[2]
            .events
            .iter()
            .any(|e| e.effect == Effect::NoTarget)
    );
    assert!(
        t.ticks[2]
            .events
            .iter()
            .any(|e| e.effect == Effect::BreakShield(0) && e.pool_target() == Some(1))
    );
}

#[test]
fn three_full_routes_stop_at_36_even_in_a_cycle() {
    let mut b = [None; 12];
    for (i, d) in [
        Right, Right, Right, Down, Up, Down, Left, Down, Up, Left, Up, Left,
    ]
    .into_iter()
    .enumerate()
    {
        b[i] = Some(Card::new(Spark, d));
    }
    let t = duel([b, b], 8);
    assert_eq!(t.ticks.len(), 39);
    assert_eq!(t.end().map(|s| s.score), [72, 72]);
}

#[test]
fn every_development_shop_meets_its_guarantees() {
    use std::collections::HashSet;
    assert_eq!(
        [1, 2, 3, 4].map(|tier| roster().iter().filter(|c| c.tier == tier).count()),
        [22, 16, 7, 3]
    );
    let mut scoring = HashSet::new();
    for a in roster().iter().filter(|c| c.tier == 1) {
        for b in roster().iter().filter(|c| c.tier == 1 && c.id != a.id) {
            if duel([row(&[a.id, b.id]), [None; 12]], 1).end()[0].score > 0 {
                scoring.insert((a.id, b.id));
            }
        }
    }
    for seed in 50001..=70000 {
        for r in 1..=8 {
            let ids = offers(seed, r);
            for (i, &id) in ids.iter().enumerate() {
                assert!(!ids[..i].contains(&id));
                assert!(id.def().tier <= r.div_ceil(2));
            }
            if r == 1 {
                assert!(
                    ids.iter()
                        .any(|&a| ids.iter().any(|&b| scoring.contains(&(a, b))))
                );
            }
            if r == 1 || r == 3 {
                assert!(
                    ids.iter()
                        .any(|id| matches!(id, Spark | Ember | Flint | Scout | Breaker | Thief))
                );
            }
            if r == 7 {
                assert!(ids.iter().any(|id| id.def().tier == 4));
            }
        }
    }
}

#[test]
fn pre_rolled_offer_dirs_are_deterministic_and_unbiased() {
    let mut counts = [0usize; 4];
    for seed in 1..=10_000u64 {
        let d1 = offer_dirs(seed, 1);
        assert_eq!(d1, offer_dirs(seed, 1));
        let offers_1 = shop_offers(seed, 1);
        let ids_1 = offers(seed, 1);
        for i in 0..6 {
            assert_eq!(
                offers_1[i],
                Offer {
                    id: ids_1[i],
                    dir: d1[i]
                }
            );
            counts[d1[i] as usize] += 1;
        }
    }
    let total: usize = counts.iter().sum();
    assert_eq!(total, 60_000);
    for &c in &counts {
        assert!(
            (14_000..=16_000).contains(&c),
            "unbalanced offer_dirs counts: {counts:?}"
        );
    }
    let mut r = Run::new(28);
    let expected = r.shop.offers[4].unwrap();
    assert!(r.accept(Buy { slot: 4, at: 4 }));
    let bought = r.shop.board[4].unwrap();
    assert_eq!((bought.id, bought.dir), (expected.id, expected.dir));
    assert!(r.shop.offers[4].is_none());
    assert!(r.accept(Undo));
    assert_eq!(r.shop.offers[4], Some(expected));
    assert!(r.shop.board[4].is_none());
}
