use arena_alchemy::{Action::*, *};

fn hero(c: &Content, name: &str, id: u32, battles: u32) -> Unit {
    Unit {
        battles,
        ..make(c, id, c.hero(name).unwrap())
    }
}
fn shop(names: &[&str]) -> (Content, Tower, Run) {
    let (c, t) = (Content::default(), Tower::default());
    let mut r = Run::new(&c, &t, 1);
    r.team = names
        .iter()
        .enumerate()
        .map(|(i, n)| hero(&c, n, 500 + i as u32, 1))
        .collect();
    (c, t, r)
}
fn names(r: &Run) -> String {
    let team = r.team.iter().map(|u| u.looks[0].as_str());
    let bench = r
        .bench
        .iter()
        .map(|u| u.as_ref().map_or("-", |u| u.looks[0].as_str()));
    team.chain(["|"]).chain(bench).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_bench_neither_fights_nor_learns() {
    let (c, t, mut r) = shop(&["Fighter"]);
    r.act(
        &c,
        &t,
        Buy {
            offer: 0,
            place: BENCH,
        },
    )
    .unwrap();
    assert!(r.bench[0].is_some() && r.team.len() == 1);
    let f = r.act(&c, &t, StartFight).unwrap().unwrap();
    assert_eq!(f.stats.iter().filter(|s| s.side == 0).count(), 1);
    assert_eq!(r.bench[0].as_ref().unwrap().battles, 0);
    assert_eq!(r.team[0].battles, 2);
    let from = BENCH;
    assert!(
        r.act(&c, &t, Fuse { from, into: 0 }).is_err(),
        "it has never fought"
    );
}

#[test]
fn places_trade_when_there_is_no_room() {
    let five = ["Fighter", "Keeper", "Guardian", "Injector", "Fighter"];
    let (c, t, mut r) = shop(&five);
    r.act(
        &c,
        &t,
        Reorder {
            from: 0,
            to: BENCH + 1,
        },
    )
    .unwrap();
    assert_eq!(names(&r), "Keeper Guardian Injector Fighter | - Fighter");
    r.act(
        &c,
        &t,
        Reorder {
            from: BENCH + 1,
            to: 4,
        },
    )
    .unwrap();
    assert_eq!(names(&r), "Keeper Guardian Injector Fighter Fighter | - -");
    r.act(&c, &t, Reorder { from: 0, to: BENCH }).unwrap();
    r.act(&c, &t, Reorder { from: 0, to: BENCH }).unwrap();
    assert_eq!(names(&r), "Keeper Injector Fighter Fighter | Guardian -");
    r.team.push(hero(&c, "Keeper", 700, 1));
    r.act(&c, &t, Reorder { from: BENCH, to: 1 }).unwrap();
    assert_eq!(
        names(&r),
        "Keeper Guardian Fighter Fighter Keeper | Injector -"
    );
    r.validate(&c).unwrap();
    assert!(
        r.act(
            &c,
            &t,
            Buy {
                offer: 0,
                place: BENCH
            }
        )
        .is_err()
    );
    assert!(
        r.act(
            &c,
            &t,
            Reorder {
                from: 0,
                to: BENCH + 2
            }
        )
        .is_err()
    );
}

#[test]
fn the_bench_fuses_stacks_and_sells() {
    let (c, t, mut r) = shop(&["Fighter", "Keeper", "Keeper"]);
    r.act(&c, &t, Reorder { from: 1, to: BENCH }).unwrap();
    let before = r.clone();
    r.act(
        &c,
        &t,
        Fuse {
            from: BENCH,
            into: 0,
        },
    )
    .unwrap();
    assert_eq!(names(&r), "Fighter Keeper | - -");
    r.act(&c, &t, Cancel).unwrap();
    assert_eq!(r, before);
    // Into the bench, from the front of it.
    r.act(
        &c,
        &t,
        Fuse {
            from: 0,
            into: BENCH,
        },
    )
    .unwrap();
    assert_eq!(r.fusion.as_ref().unwrap().unit, BENCH);
    r.act(&c, &t, SwapTrigger).unwrap();
    r.act(&c, &t, Seal).unwrap();
    assert_eq!(r.bench[0].as_ref().unwrap().nodes.len(), 2);
    r.act(
        &c,
        &t,
        Stack {
            from: 0,
            into: BENCH,
        },
    )
    .unwrap();
    let gold = r.gold;
    r.act(&c, &t, Sell { unit: BENCH }).unwrap();
    assert_eq!((names(&r).as_str(), r.gold), ("| - -", gold + c.sell));
}

#[test]
fn every_offered_action_works() {
    let (c, t, mut r) = shop(&["Fighter", "Keeper", "Guardian", "Injector"]);
    r.gold = 9;
    r.act(
        &c,
        &t,
        Reorder {
            from: 3,
            to: BENCH + 1,
        },
    )
    .unwrap();
    for a in r.legal_actions(&c) {
        let mut n = r.clone();
        n.act(&c, &t, a.clone())
            .unwrap_or_else(|e| panic!("{a:?}: {e}"));
        n.validate(&c).unwrap_or_else(|e| panic!("{a:?}: {e}"));
    }
}
