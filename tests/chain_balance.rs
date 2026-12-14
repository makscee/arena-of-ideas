//! Exercise the real binary and independently replay its commands through
//! fresh games. No GUI, network, or validation seeds needed.
use arena_of_ideas::chains::model::{Command::*, *};
use serde_json::{Value, json};
use std::process::Command as Process;

fn sim(args: &[&str]) -> Value {
    let output = Process::new(env!("CARGO_BIN_EXE_chain_sim"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn all_opening_placements_and_triggers() {
    // With pre-rolled shop arrows: 15 pairs × 12 × 11, 30 ordered fusions × 12,
    // six singles × 12 and pass. Teacher adds five boosted singles × 12.
    let simple = 15 * 12 * 11 + 30 * 12 + 6 * 12 + 1;
    let walk = sim(&["--opening", "28"]);
    assert_eq!(walk["boards"], simple + 5 * 12);
    assert_eq!(walk["wdl"], json!([0, 0, 2473]));
    assert_eq!(walk["draw"], json!([71080, "Space"]));
    assert_eq!(walk["best"]["blocked"], json!([0, 4]));
    // Sculptor turns and boosts the card above it, expanding distinct legal boards.
    let sculptor = sim(&["--opening", "81030", "--reference"]);
    assert_eq!(sculptor["boards"], 3229);
    assert_eq!(sculptor["best"]["score"], json!([3, 1]));
    assert_eq!(sculptor["forced"], false);
    let teacher = sim(&["--opening", "81056", "--reference"]);
    assert_eq!(teacher["wdl"], json!([0, 1, 2472]));
    assert_eq!(teacher["forced"], false);
    assert_eq!(
        sim(&["--opening", "81031", "--reference"])["wdl"],
        json!([0, 0, simple])
    );
}

fn buy(slot: usize, at: usize) -> Command {
    Buy { slot, at }
}

#[test]
fn same_draw_win_loss_and_restart() {
    let seed = 81009;
    let mut run = Run::new(seed);
    let original = run.clone();
    // Fusing Bolt into Scout at A2 wins [3, 1]; putting Bolt alone at A2 loses [0, 1].
    for (cmds, expected) in [
        (
            vec![
                buy(4, 4),
                buy(0, 5),
                Infuse {
                    receiver: 4,
                    donor: 5,
                },
                Fight,
            ],
            [3, 1],
        ),
        (vec![buy(0, 4), buy(4, 5), Fight], [0, 1]),
    ] {
        assert_eq!(original.shop, run.shop);
        assert_eq!(original.champion, run.champion);
        for cmd in cmds {
            assert!(run.accept(cmd));
        }
        let battle = run.battle.as_ref().unwrap();
        assert_eq!(battle.initial[1].board, opponent(seed, 1));
        assert_eq!(battle.end().map(|s| s.score), expected);
        run = Run::new(seed);
    }
    let fresh = Run::new(seed + 1);
    assert_ne!(fresh.shop.offers, original.shop.offers);
    assert_ne!(fresh.champion, original.champion);
    assert_eq!(sim(&["--opening", "81009"])["wdl"], json!([18, 64, 3159]));
}

#[test]
fn traces_replay_and_match_production() {
    let seed = 81001;
    let trace = sim(&["--trace", "81001", "Pivot"]);
    let mut run = Run::new(seed);
    let history = pilot_history(seed, Policy::Pivot);
    for (r, turn) in history.rounds.iter().enumerate() {
        let row = &trace[r];
        assert_eq!(row["round"], r + 1);
        assert_eq!(row["offers"], json!(offers(seed, run.round)));
        assert_eq!(row["commands"], json!(turn.commands));
        for cmd in serde_json::from_value::<Vec<Command>>(row["commands"].clone()).unwrap() {
            assert!(run.accept(cmd));
        }
        assert!(run.accept(Fight));
        let t = run.battle.as_ref().unwrap();
        assert_eq!(t.initial[0].board, turn.board);
        assert_eq!(row["score"], json!(t.end().map(|s| s.score)));
        assert_eq!(run.accept(Continue), r < 7);
    }
}

#[test]
#[ignore = "full frozen development trial and paired candidate, run before tuning"]
fn matched_development() {
    let path = std::env::temp_dir().join(format!("chain-baseline-{}.json", std::process::id()));
    let file = path.to_str().unwrap();
    let base = sim(&["--trial", "--save", file]);
    let alt = sim(&["--trial", "--against", file, "--mana"]);
    std::fs::remove_file(path).unwrap();
    let frozen: Value = serde_json::from_str(
        include_str!("../balance/pool/results.jsonl")
            .lines()
            .find(|line| line.contains("\"arm\":\"rescue\""))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(base["actions"]["bought"], frozen["buys"]);
    assert_eq!(base["robin"]["score_p50_p95_max"], frozen["q"]);
    assert_eq!(base["robin"]["duels"], 27000);
    for (i, p) in POLICIES.iter().enumerate() {
        let points = base["robin"]["points_pct"][i].as_f64().unwrap();
        assert!((points - frozen["win"][format!("{p:?}")].as_f64().unwrap()).abs() < 0.051);
    }
    let forced: Vec<_> = base["openings"]["forced"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["seed"].as_u64().unwrap())
        .collect();
    assert_eq!(forced, [81030, 81031, 81040, 81062, 81078]);
    assert_eq!(base["openings"]["danger"].as_array().unwrap().len(), 8);
    assert_eq!(base["openings"]["mixed"], 56);
    assert_eq!(
        base["regenerated"]["champion"]["blind_wdl"],
        json!([3608, 86, 2306])
    );
    assert_eq!(
        base["regenerated"]["champion"]["scouted_wdl"],
        json!([3752, 77, 2171])
    );
    for report in [&base, &alt] {
        assert_eq!(report["shops"]["broken"], json!([]));
        assert_eq!(report["shops"]["missing_scoring_pair"], json!([]));
        assert_eq!(report["unbought"], json!([]));
        for round in report["regenerated"]["rounds"].as_array().unwrap() {
            assert_eq!(
                round["wdl"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap())
                    .sum::<u64>(),
                6000
            );
        }
    }
    for i in 0..10 {
        if i != 1 {
            assert_eq!(
                alt["paired"]["player_only"]["blind_by_plan"][i]["lift"]["pct"],
                0.
            );
        }
    }
    assert!(alt["paired"]["changed_draws"][7].as_u64().unwrap() > 0);
    assert_ne!(alt["fixed"]["champion"], alt["regenerated"]["champion"]);
}

#[test]
fn same_draw_mana_counter_line() {
    // All eight pairs of purchases contain the same names. Only R2
    // order differs. The regenerated draw still has the same Champion.
    let a = sim(&["--trace", "81061", "Spell", "--reference"]);
    let b = sim(&["--trace", "81061", "Spell", "--mana"]);
    for r in 0..8 {
        assert_eq!(a[r]["offers"], b[r]["offers"]);
        assert_eq!(a[r]["rival"], b[r]["rival"]);
        let buys = |row: &Value| {
            row["commands"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|cmd| cmd["Buy"]["slot"].as_u64())
                .collect::<Vec<_>>()
        };
        let mut baseline = buys(&a[r]);
        if r == 1 {
            assert_eq!(baseline, [2, 5]);
            baseline.reverse();
        }
        assert_eq!(baseline, buys(&b[r]));
    }
    assert_eq!(a[7]["score"], json!([20, 31]));
    assert_eq!(b[7]["score"], json!([15, 28]));
}

#[test]
fn pivot_prioritizes_breaker_without_changing_the_shop() {
    let seed = (81001..=81600)
        .find(|&seed| {
            let o = offers(seed, 3);
            o.contains(&Id::Ember) && o.contains(&Id::Breaker)
        })
        .unwrap();
    let mut shop = Shop::first(seed);
    shop.offers = shop_offers(seed, 3).map(Some);
    let first = |policy| {
        let Buy { slot, .. } = pilot_turn(&shop, seed, policy, 3).commands[0] else {
            panic!("no purchase")
        };
        shop.offers[slot].unwrap().id
    };
    assert_eq!(first(Policy::Pivot.trial()), Id::Ember);
    assert_eq!(first(Policy::Pivot), Id::Breaker);
    assert_eq!(POLICIES.len(), 10);
}

#[test]
#[ignore = "round-two development reference, no validation seeds"]
fn fresh_development_reference() {
    let report = sim(&["--fresh"]);
    assert_eq!(report["first"], 210001);
    assert_eq!(report["shops"]["first"], 220001);
    assert_eq!(report["robin"]["duels"], 27000);
    assert_eq!(report["robin"]["ahead_in_every_matchup"], json!([3]));
    assert_eq!(report["openings"]["mixed"], 53);
    let forced: Vec<_> = report["openings"]["forced"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["seed"].as_u64().unwrap())
        .collect();
    assert_eq!(
        forced,
        [
            210030, 210040, 210043, 210044, 210056, 210057, 210061, 210067, 210075, 210094
        ]
    );
    assert_eq!(report["openings"]["forced_ok"], false);
    assert_eq!(report["robin"]["ok"], false);
}

#[test]
fn fresh_experiments_require_an_unambiguous_comparison() {
    for args in [
        &["--fresh", "--experiment", "combined"][..],
        &["--fresh", "--round-three"],
        &["--fresh", "--experiment", "balance", "--against", "unused"],
        &["--round-three", "--experiment", "reserve"],
        &["--round-three", "--fresh"],
        &["--round-three", "--round-four"],
        &["--round-four", "--mana"],
        &["--round-four", "--experiment", "follow"],
        &[
            "--round-three",
            "--experiment",
            "bank",
            "--against",
            "unused",
        ],
        &[
            "--round-four",
            "--experiment",
            "balance",
            "--against",
            "unused",
        ],
        &["--round-three", "--trial"],
        &[
            "--round-three",
            "--experiment",
            "combined",
            "--against",
            "unused",
        ],
        &["--trial", "--experiment", "opening", "--opening", "210044"],
        &["--fresh", "--opening", "210044"],
        &["--experiment", "unknown", "--trace", "210349", "Rampart"],
        &["--experiment", "shield", "--against", "unused"],
    ] {
        let out = Process::new(env!("CARGO_BIN_EXE_chain_sim"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("--experiment"));
    }
}

#[test]
fn opening_preference_changes_the_purchase_but_not_the_draw() {
    let base = sim(&["--opening", "210044", "--reference"]);
    let alt = sim(&["--opening", "210044", "--experiment", "combined"]);
    assert_eq!(base["offers"], alt["offers"]);
    assert_eq!(base["draw"], alt["draw"]);
    assert_eq!(base["draw"], json!([71028, "Spell"]));
    assert_ne!(base["rival"], alt["rival"]);
    assert_eq!(base["best"]["score"], json!([2, 1]));
    assert_eq!(alt["best"]["score"], json!([2, 1]));
    assert_eq!(alt["wdl"], json!([5, 129, 2279]));
    // An opening with only draws also passes the forced-loss limit.
    let draw = sim(&["--opening", "210057", "--experiment", "combined"]);
    assert_eq!(draw["wdl"], json!([0, 2413, 0]));
    assert_eq!(draw["forced"], false);
}

#[test]
#[ignore = "round-three frozen reference, development only"]
fn third_round_reference() {
    let report = sim(&["--round-three"]);
    assert_eq!(report["first"], 410001);
    assert_eq!(report["shops"]["first"], 420001);
    assert_eq!(report["robin"]["duels"], 27000);
    assert_eq!(report["robin"]["ahead_in_every_matchup"], json!([3]));
    assert_eq!(report["robin"]["matrix_pct"][3][7], 50.75);
    assert_eq!(report["regenerated"]["rounds"][0]["zero_zero"], 567);
    assert_eq!(report["openings"]["mixed"], 59);
    let forced: Vec<_> = report["openings"]["forced"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["seed"].as_u64().unwrap())
        .collect();
    assert_eq!(forced, [410041, 410050, 410065, 410069]);
    assert_eq!(report["openings"]["forced_ok"], true);
    assert_eq!(report["robin"]["ok"], false);
}

#[test]
#[ignore = "round-three paired development comparison, no validation seeds"]
fn engine_reserve_preserves_openings_and_breaks_the_sweep() {
    let path = std::env::temp_dir().join(format!("engine-reference-{}.json", std::process::id()));
    let file = path.to_str().unwrap();
    let reference = sim(&["--round-three", "--save", file]);
    let candidate = sim(&[
        "--round-three",
        "--experiment",
        "balance",
        "--against",
        file,
    ]);
    std::fs::remove_file(path).unwrap();
    assert_eq!(candidate["openings"], reference["openings"]);
    assert_eq!(candidate["shops"], reference["shops"]);
    let live = &candidate["regenerated"];
    assert_eq!(live["rounds"][0], reference["regenerated"]["rounds"][0]);
    assert_eq!(candidate["paired"]["changed_draws"][0], 0);
    assert_eq!(candidate["paired"]["changed_draws"][1], 0);
    assert_eq!(candidate["robin"]["ok"], true);
    let matrix = &candidate["robin"]["matrix_pct"];
    for (a, b) in [(7, 3), (3, 9), (9, 7)] {
        assert!(matrix[a][b].as_f64().unwrap() > 50.);
    }
    assert_eq!(live["stalls_ok"], true);
    assert_eq!(live["champion"]["blind_win_ok"], true);
    assert_eq!(live["champion"]["lift_ok"], true);
}

#[test]
#[ignore = "fourth round, development only"]
fn fourth_round_reference() {
    let report = sim(&["--round-four"]);
    assert_eq!(report["regenerated"]["rounds"][0]["zero_zero"], 588);
    assert_eq!(report["robin"]["ahead_in_every_matchup"], json!([]));
    assert_eq!(report["openings"]["forced"].as_array().unwrap().len(), 8);
    assert_eq!(report["openings"]["mixed"], 51);
    assert_eq!(report["first"], 610001);
    assert_eq!(report["shops"]["first"], 620001);
    assert_eq!(report["robin"]["duels"], 27000);
    assert_eq!(
        report["openings"]["seed_wdl"].as_array().unwrap().len(),
        100
    );
}

#[test]
fn straight_openings_collapse_equivalent_paths() {
    let walk = sim(&["--opening", "28"]);
    let straight = &walk["straight"];
    assert_eq!(straight["best_result"], 2);
    let paths = straight["scoring_routes"].as_array().unwrap();
    // Both Well then Bolt and the same two lines fused give 3 with 1 Mana.
    let hits: Vec<_> = paths
        .iter()
        .filter(|v| v[0] == json!([3, 0, 1, 0]))
        .collect();
    assert_eq!(hits.len(), 1);
    assert!(paths.iter().all(|v| v[0][0].as_u64().unwrap() > 0));
}

#[test]
fn fourth_round_invests_after_a_hit_and_spends_saved_gold() {
    let base = sim(&["--opening", "610023", "--reference"]);
    let growth = sim(&["--opening", "610023", "--experiment", "growth"]);
    assert_eq!(base["offers"], growth["offers"]);
    assert_eq!(base["draw"], growth["draw"]);
    assert_ne!(base["rival"], growth["rival"]);
    assert_eq!(growth["wdl"][2], 0);
    assert_eq!(growth["straight"]["best_result"], 0);
    let bank = sim(&["--trace", "71078", "Pressure", "--experiment", "bank"]);
    let buys = |r: usize| {
        bank[r]["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c.get("Buy").is_some())
            .count()
    };
    assert_eq!((buys(0), buys(1)), (1, 3));
    assert_eq!(bank[0]["player"], "A2 Spark→ V2");
    let space = sim(&["--opening", "28", "--experiment", "follow"]);
    assert_eq!(space["rival"], sim(&["--opening", "28"])["rival"]);
}

#[test]
#[ignore = "fourth round paired development result, validation stays sealed"]
fn improved_openings_still_miss_the_sweep_limit() {
    let path = std::env::temp_dir().join(format!("fourth-reference-{}.json", std::process::id()));
    let file = path.to_str().unwrap();
    let reference = sim(&["--round-four", "--save", file]);
    let candidate = sim(&["--round-four", "--experiment", "follow", "--against", file]);
    std::fs::remove_file(path).unwrap();
    assert_eq!(candidate["shops"], reference["shops"]);
    assert_eq!(candidate["openings"]["forced"].as_array().unwrap().len(), 3);
    assert_eq!(candidate["regenerated"]["rounds"][0]["zero_zero"], 624);
    assert_eq!(candidate["robin"]["ahead_in_every_matchup"], json!([2]));
    assert_eq!(candidate["robin"]["ok"], false);
    let matrix = &candidate["robin"]["matrix_pct"];
    assert_eq!(matrix[2][8], 30100. / 600.);
    let delta = &candidate["paired"]["combined"]["matchups"];
    let diff =
        matrix[2][8].as_f64().unwrap() - reference["robin"]["matrix_pct"][2][8].as_f64().unwrap();
    assert!((delta[2][8]["pct"].as_f64().unwrap() - diff).abs() < 1e-10);
    assert_eq!(
        candidate["paired"]["opponent_change"]["matchups"][2][8]["ci95"],
        json!([0., 0.])
    );
}

#[test]
fn monument_at_the_junction_changes_matchup_scores() {
    let last_shop = |pilot: &str| {
        let trace = sim(&["--trace", "610005", pilot, "--experiment", "follow"]);
        let mut run = Run::new(610005);
        for row in trace.as_array().unwrap() {
            for cmd in serde_json::from_value::<Vec<Command>>(row["commands"].clone()).unwrap() {
                assert!(run.accept(cmd));
            }
            if run.round < 8 {
                assert!(run.accept(Fight));
                assert!(run.accept(Continue));
            }
        }
        run.shop
    };
    let engine = last_shop("Engine");
    assert_eq!(engine.board[1].unwrap().id, Id::Monument);
    assert_eq!(engine.board[5].unwrap().id, Id::Eclipse);
    let swapped = engine.changed(Move(1, 5)).unwrap();
    let scores = |rival| {
        let other = last_shop(rival).fight_board().unwrap();
        [&engine, &swapped].map(|s| {
            duel([s.fight_board().unwrap(), other], 8)
                .end()
                .map(|x| x.score)
        })
    };
    let trail = scores("Trail");
    let pressure = scores("Pressure");
    assert_ne!(trail[0], trail[1]);
    assert_ne!(pressure[0], pressure[1]);
}

#[test]
#[ignore = "round four frozen development candidate, never selects holdout"]
fn shatter_keeps_openings_and_forms_a_counter_cycle() {
    let path = std::env::temp_dir().join(format!("shatter-reference-{}.json", std::process::id()));
    let file = path.to_str().unwrap();
    let reference = sim(&["--round-four", "--save", file]);
    let candidate = sim(&["--round-four", "--experiment", "shatter", "--against", file]);
    std::fs::remove_file(path).unwrap();
    assert_eq!(candidate["shops"], reference["shops"]);
    assert_eq!(candidate["openings"]["forced"].as_array().unwrap().len(), 3);
    assert_eq!(
        candidate["openings"]["seed_wdl"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v[1][0] != 0)
            .count(),
        77
    );
    assert_eq!(candidate["regenerated"]["rounds"][0]["zero_zero"], 624);
    assert_eq!(candidate["robin"]["ok"], true);
    let matrix = &candidate["robin"]["matrix_pct"];
    let rows = candidate["robin"]["seed_half_points_upper_triangle"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 600);
    let mut col = 0;
    for i in 0..10 {
        for j in i + 1..10 {
            let total: u64 = rows.iter().map(|r| r[col].as_u64().unwrap()).sum();
            assert!((total as f64 / 12. - matrix[i][j].as_f64().unwrap()).abs() < 1e-10);
            col += 1;
        }
    }
    for (i, j) in [(8, 2), (2, 3), (3, 9), (9, 8)] {
        assert!(matrix[i][j].as_f64().unwrap() >= 50.5);
    }
    assert_eq!(candidate["unbought"], json!([]));
    let live = &candidate["regenerated"];
    assert_eq!(live["stalls_ok"], true);
    assert_eq!(live["champion"]["blind_win_ok"], true);
    assert_eq!(live["champion"]["lift_ok"], true);
}
