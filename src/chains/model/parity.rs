use super::*;
use Direction::*;
use Id::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::process::{Command as Process, Stdio};

fn board(b: Board) -> Value {
    Value::Array(
        b.map(|c| match c {
            None => Value::Null,
            Some(c) => json!([
                c.lines().map(|id| id.def().name).collect::<Vec<_>>(),
                c.dir as usize,
                c.value
            ]),
        })
        .into(),
    )
}
fn battle(t: &Timeline) -> Value {
    let ticks: Vec<_> = t
        .ticks
        .iter()
        .filter(|t| !t.settlement())
        .map(|t| {
            json!([
                t.chain,
                t.actors.map(|i| i.map_or(-1, |i| i as i32)),
                t.after.map(|s| s.damage)
            ])
        })
        .collect();
    json!([
        ticks,
        t.end().map(|s| json!([
            s.mana,
            s.charge,
            s.shield,
            s.blocked,
            s.score,
            s.board.map(|c| c.map(|c| c.value))
        ]))
    ])
}
fn fixture(a: Id, z: Id) -> (Board, u32, Board) {
    let mut b = [None; 12];
    b[4] = Card::new(a, Right).fuse(Card::new(z, Left));
    for (i, id, d) in [
        (5, Spark, Right),
        (0, Well, Right),
        (3, Guardian, Down),
        (11, Flint, Up),
        (7, Dynamo, Left),
        (6, Bolt, Left),
    ] {
        b[i] = Some(Card::new(id, d));
    }
    let mut shop = Shop::first(0);
    shop.board = b;
    shop.start().unwrap();
    (b, shop.gold - 6, shop.fight_board().unwrap())
}

#[test]
fn every_order_and_seat() {
    for a in roster() {
        for z in roster() {
            let (left, _, right) = fixture(a.id, z.id);
            let pair = left[4].unwrap();
            assert_eq!(pair.dir, Right);
            assert_eq!(pair.value, (a.value + z.value) / 2);
            assert!(pair.fuse(pair).is_none());
            let t = duel([left, right], 8);
            let rev = duel([right, left], 8);
            assert_eq!(t.ticks.len(), rev.ticks.len());
            let mut seen = [[0u16; 2]; 3];
            for (x, y) in t.ticks.iter().zip(&rev.ticks) {
                for (p, mask) in seen[x.chain - 1].iter_mut().enumerate() {
                    assert_eq!(x.actors[p], y.actors[1 - p]);
                    assert_eq!(x.before[p], y.before[1 - p]);
                    assert_eq!(x.after[p], y.after[1 - p]);
                    if let Some(i) = x.actors[p] {
                        assert_eq!(*mask & (1 << i), 0);
                        *mask |= 1 << i;
                    }
                }
            }
        }
    }
}

/// Run explicitly with Node available, including both independent card hashes.
/// These are development and ghost seeds only. Keep the validation block sealed.
#[test]
#[ignore = "requires Node and the frozen rescue trial"]
fn rescue_parity() {
    let mut child = Process::new("node")
        .arg("src/chains/model/parity.mjs")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut check = |rust: Value, case: String| {
        let js: Value =
            serde_json::from_str(&lines.next().expect("trial ended early").unwrap()).unwrap();
        assert_eq!(rust, js, "{case}");
    };
    for seed in 50001..=70000 {
        for round in 1..=8 {
            let ids = offers(seed, round);
            check(
                json!([seed, round, ids.map(|id| id.def().name)]),
                format!("offers {seed}/{round}"),
            );
        }
    }
    check(
        json!("4596ec41b9363966a4685029e90dd55e1c14f8eba3134ff390fcd7396c74fb80"),
        "shops digest".into(),
    );
    for a in roster() {
        for z in roster() {
            let (b, gold, c) = fixture(a.id, z.id);
            check(
                json!([board(b), gold, board(c), battle(&duel([b, c], 8))]),
                format!("{} + {}", a.name, z.name),
            );
        }
    }
    for i in 0..GHOST_COUNT {
        let live = ghost(i);
        let h = pilots::trial_history(live.seed, live.policy);
        for (r, turn) in h.rounds.iter().enumerate() {
            check(
                json!([
                    h.seed,
                    format!("{:?}", live.policy),
                    r + 1,
                    board(turn.board)
                ]),
                format!("ghost {i}, round {}", r + 1),
            );
        }
    }
    check(
        json!("4e8ed5547386fe70757bfd978533bea428fda5978b96255bbf3f3a311d65fdf0"),
        "ghost digest".into(),
    );
    for seed in 81001..=81600 {
        let mut finals = vec![];
        for policy in POLICIES {
            let h = pilots::trial_history(seed, policy);
            check(
                json!(h.rounds.each_ref().map(|r| board(r.board))),
                format!("history {seed}/{policy:?}"),
            );
            let b = h.rounds[7].board;
            for (j, &other) in finals.iter().enumerate() {
                check(
                    battle(&duel([b, other], 8)),
                    format!("duel {seed}/{policy:?}/{:?}", POLICIES[j]),
                );
            }
            finals.push(b);
        }
    }
    assert!(lines.next().is_none());
    assert!(child.wait().unwrap().success());
}
