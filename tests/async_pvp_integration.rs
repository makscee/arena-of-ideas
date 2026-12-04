//! Integration tests for Arena of Ideas v6 Async PvP backend & client (mission games#26, slice #31).
//!
//! Covers:
//! 1. Protocol validation, serialization, UTC day-key calendar math & custom catalog support.
//! 2. Blind same-round ghost submission & matching (R1–R11) over real HTTP + SQLite (plus sparse fallback).
//! 3. Locked 24h Daily Champion persistence across restarts & mid-run pinning across UTC midnight.
//! 4. Round 12 Crown Fight verification, Top-3 visibility gate (hidden before first defeat, visible after),
//!    and deterministic pairwise round-robin Top-3 Contender standings.
//! 5. Nightly coronation rollover (endpoint, idempotency, unbeaten carry-over, clock advance & CLI).
//! 6. Seamless `AsyncArenaClient` offline-only & unreachable-server transparent fallback.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use arena_of_ideas::async_pvp::{
    AsyncArenaClient, AsyncPvpError, AsyncPvpServerHandle, AsyncPvpService, CoronationRequest,
    CrownSubmitRequest, GhostSource, PlayerBoardSnapshot, SubmitGhostRequest, TransportMode,
    default_pure_catalog, next_utc_day_key, parse_utc_day_key, prev_utc_day_key,
    utc_day_key_from_unix, verify_crown_victory,
};
use arena_of_ideas::battle::{Outcome, PureConfig, UnitSpec, fight_pure};
use arena_of_ideas::run::{CardCatalog, CatalogCard, SnapshotCard, tier_budget};

fn card(id: &str, awoken: bool) -> SnapshotCard {
    SnapshotCard {
        card_id: id.to_string(),
        awoken,
    }
}

fn board(
    catalog: &CardCatalog,
    round: u32,
    tag: &str,
    lanes: [Vec<SnapshotCard>; 5],
) -> PlayerBoardSnapshot {
    let raw = arena_of_ideas::run::BoardSnapshot { round, lanes };
    PlayerBoardSnapshot::from_board_snapshot(&raw, catalog, tag).expect("test board must be valid")
}

/// Strong Round 12 counter-boards that deterministically beat the seeded Day-0 Champion ("Archon Mira")
/// while staying strictly within the 12★ Tier Budget.
fn champion_beating_boards(catalog: &CardCatalog) -> Vec<PlayerBoardSnapshot> {
    let champ = arena_of_ideas::async_pvp::seeded_daily_champion(catalog, "2026-12-04", 0);

    // Build 4 distinct 12★ boards with varied lane pressure (including Lane 5 open-lane punish)
    // and assert each one deterministically defeats Archon Mira.
    let candidates = vec![
        // 1. Heavy unopposed Lane 5 blitz + multi-strike front pressure (12★)
        board(
            catalog,
            12,
            "ContenderAlpha",
            [
                vec![card("Knight", true), card("Dual Wielder", true)], // 2★
                vec![card("Dual Wielder", true), card("Archer", true)], // 2★
                vec![card("Knight", true), card("Pack Leader", false)], // 4★
                vec![card("Dual Wielder", true)],                       // 1★
                vec![
                    card("Archer", true),
                    card("Dual Wielder", true),
                    card("Dual Wielder", true),
                ], // 3★ unopposed burst!
            ],
        ),
        // 2. Twin Pack Leader + Dual Wielder swarm (12★)
        board(
            catalog,
            12,
            "ContenderBeta",
            [
                vec![card("Knight", true), card("Pack Leader", false)], // 4★
                vec![card("Dual Wielder", true)],                       // 1★
                vec![card("Dual Wielder", true)],                       // 1★
                vec![card("Knight", true), card("Pack Leader", false)], // 4★
                vec![card("Dual Wielder", true), card("Archer", true)], // 2★
            ],
        ),
        // 3. Vanguard Bow + Dual Wielder lane-5 rush (12★)
        board(
            catalog,
            12,
            "ContenderGamma",
            [
                vec![card("Vanguard Bow", false)],                      // 2★
                vec![card("Captain", true)],                            // 2★
                vec![card("Vanguard Bow", false)],                      // 2★
                vec![card("Knight", true), card("Dual Wielder", true)], // 2★
                vec![
                    card("Knight", true),
                    card("Dual Wielder", true),
                    card("Dual Wielder", true),
                    card("Archer", true),
                ], // 4★
            ],
        ),
        // 4. All-in Dual Wielder + Archer + Dragon Egg tempo (12★)
        board(
            catalog,
            12,
            "ContenderDelta",
            [
                vec![card("Dragon Egg", true), card("Dual Wielder", true)], // 2★
                vec![card("Dragon Egg", true), card("Dual Wielder", true)], // 2★
                vec![card("Knight", true), card("Dual Wielder", true)],     // 2★
                vec![card("Archer", true), card("Dual Wielder", true)],     // 2★
                vec![
                    card("Archer", true),
                    card("Archer", true),
                    card("Dual Wielder", true),
                    card("Dual Wielder", true),
                ], // 4★
            ],
        ),
    ];

    for b in &candidates {
        let v = verify_crown_victory(catalog, PureConfig::default(), b, &champ.board)
            .expect("verify crown");
        assert!(
            v.won(),
            "test fixture {} must beat seeded Archon Mira, got {:?} (you_hp={}, champ_hp={})",
            b.player_tag,
            v.outcome,
            v.player_hp_remaining,
            v.champion_hp_remaining
        );
    }
    candidates
}

#[test]
fn protocol_validation_utc_calendar_and_custom_catalog() {
    let cat = default_pure_catalog();
    cat.validate().expect("default pure catalog validates");

    // UTC calendar math across leap years and year boundaries.
    assert_eq!(utc_day_key_from_unix(0), "1970-01-01");
    assert_eq!(next_utc_day_key("2024-02-28").unwrap(), "2024-02-29");
    assert_eq!(next_utc_day_key("2024-02-29").unwrap(), "2024-03-01");
    assert_eq!(next_utc_day_key("2026-02-28").unwrap(), "2026-03-01");
    assert_eq!(next_utc_day_key("2026-12-31").unwrap(), "2027-01-01");
    assert_eq!(prev_utc_day_key("2027-01-01").unwrap(), "2026-12-31");
    assert!(parse_utc_day_key("2026-02-29").is_err());
    assert!(parse_utc_day_key("not-a-date").is_err());

    // Board snapshot validation catches empty boards, unknown cards, invalid rounds, and budget violations.
    let empty = PlayerBoardSnapshot {
        round: 1,
        lanes: Default::default(),
        tier_budget_sum: 0,
        player_tag: "   ".into(),
    };
    assert!(matches!(
        empty.validate_for_range(&cat, 1, 12),
        Err(AsyncPvpError::EmptyBoard)
    ));

    let over_budget = PlayerBoardSnapshot {
        round: 1, // limit = 2★
        lanes: [
            vec![card("Knight", false), card("Captain", false)], // 1 + 2 = 3★ > 2★
            vec![],
            vec![],
            vec![],
            vec![],
        ],
        tier_budget_sum: 3,
        player_tag: "TooRich".into(),
    };
    assert!(matches!(
        over_budget.validate_for_range(&cat, 1, 12),
        Err(AsyncPvpError::OverTierBudget {
            used: 3,
            limit: 2,
            round: 1
        })
    ));

    let unknown = PlayerBoardSnapshot {
        round: 1,
        lanes: [
            vec![card("NonexistentCard", false)],
            vec![],
            vec![],
            vec![],
            vec![],
        ],
        tier_budget_sum: 1,
        player_tag: "Tester".into(),
    };
    assert!(matches!(
        unknown.validate_for_range(&cat, 1, 12),
        Err(AsyncPvpError::UnknownCard(_))
    ));

    // Custom expanded catalog (simulating Slice 2's future roster) works seamlessly with zero hardcoding.
    let custom_cat = CardCatalog::new(
        vec![
            CatalogCard::base("squire", "Squire", 1, UnitSpec::new("Squire", 2, 2)),
            CatalogCard::base("paladin", "Paladin", 3, UnitSpec::new("Paladin", 4, 6)),
            CatalogCard::fusion(
                "dawnblade",
                "Dawnblade",
                4,
                UnitSpec::new("Dawnblade", 6, 8),
            ),
        ],
        vec![],
    );
    let offline = AsyncArenaClient::offline(custom_cat.clone()).unwrap();
    let champ = offline.get_champion(None, None).unwrap();
    assert!(champ.champion.board.tier_budget_sum <= 12);
    assert!(champ.champion.board.tier_budget_sum > 0);
    for r in 1..=11 {
        let g = offline
            .fetch_ghost(r, None, None, None, u64::from(r))
            .unwrap();
        assert_eq!(g.ghost.round, r);
        assert!(g.ghost.board.tier_budget_sum <= tier_budget(r));
        assert!(g.ghost.board.to_stacked_team(&custom_cat).is_ok());
    }
}

#[test]
fn http_ghosts_r1_to_r11_sparse_fallback_and_budget_matching() {
    let cat = default_pure_catalog();
    let svc = Arc::new(
        AsyncPvpService::open_in_memory(cat.clone())
            .unwrap()
            .with_fixed_day("2026-12-04")
            .unwrap(),
    );
    let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", svc).unwrap();
    let client = AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone()).unwrap();

    // 1. Health check over HTTP.
    let health = client.check_remote_health().unwrap();
    assert_eq!(health.status, "ok");
    assert_eq!(health.day_key, "2026-12-04");
    assert_eq!(client.last_transport(), TransportMode::Online);

    // 2. Empty DB: Rounds 1..=11 return valid seeded fallback ghosts within each round's Tier Budget.
    for r in 1..=11 {
        let resp = client.fetch_ghost(r, None, Some("Alice"), None, 0).unwrap();
        assert_eq!(client.last_transport(), TransportMode::Online);
        assert_eq!(resp.ghost.source, GhostSource::SeededFallback);
        assert_eq!(resp.ghost.round, r);
        assert!(
            resp.ghost.board.tier_budget_sum <= tier_budget(r),
            "R{r} ghost budget {} > {}",
            resp.ghost.board.tier_budget_sum,
            tier_budget(r)
        );
        // Ensure seeded ghost actually fights cleanly in Slice 3's battle engine.
        let team = resp.ghost.board.to_stacked_team(&cat).unwrap();
        let b = fight_pure(&team, &team);
        assert!(!b.events.is_empty());
    }

    // 3. Submit two Round 3 player ghosts with different Tier Budgets (2★ vs 4★).
    let r3_budget2 = board(
        &cat,
        3,
        "BudgetTwo",
        [
            vec![card("Knight", false), card("Archer", false)],
            vec![],
            vec![],
            vec![],
            vec![],
        ],
    );
    let r3_budget4 = board(
        &cat,
        3,
        "BudgetFour",
        [
            vec![card("Captain", false)],
            vec![card("Reaper", false)],
            vec![],
            vec![],
            vec![],
        ],
    );
    let s1 = client
        .submit_ghost(SubmitGhostRequest {
            run_id: Some("run-b2".into()),
            board: r3_budget2.clone(),
        })
        .unwrap();
    assert!(s1.stored);
    assert_eq!(s1.tier_budget_sum, 2);

    let s2 = client
        .submit_ghost(SubmitGhostRequest {
            run_id: Some("run-b4".into()),
            board: r3_budget4.clone(),
        })
        .unwrap();
    assert!(s2.stored);
    assert_eq!(s2.tier_budget_sum, 4);

    // 4. Fetching with target budget 4 matches BudgetFour; target budget 2 matches BudgetTwo.
    let m4 = client
        .fetch_ghost(3, Some(4), Some("Caller"), Some("run-caller"), 0)
        .unwrap();
    assert_eq!(m4.ghost.source, GhostSource::PlayerPool);
    assert_eq!(m4.pool_size, 2);
    assert_eq!(m4.ghost.player_tag, "BudgetFour");
    assert_eq!(m4.ghost.board, r3_budget4);

    let m2 = client
        .fetch_ghost(3, Some(2), Some("Caller"), Some("run-caller"), 0)
        .unwrap();
    assert_eq!(m2.ghost.source, GhostSource::PlayerPool);
    assert_eq!(m2.ghost.player_tag, "BudgetTwo");
    assert_eq!(m2.ghost.board, r3_budget2);

    // 5. Self-exclusion: excluding BudgetFour's run/player matches BudgetTwo instead.
    let ex = client
        .fetch_ghost(3, Some(4), Some("BudgetFour"), Some("run-b4"), 0)
        .unwrap();
    assert_eq!(ex.ghost.source, GhostSource::PlayerPool);
    assert_eq!(ex.ghost.player_tag, "BudgetTwo");

    // 6. Round 12 board rejected on /ghosts with HTTP 400 (NOT swallowed as offline fallback!).
    let r12 = board(
        &cat,
        12,
        "WrongEndpoint",
        [vec![card("Knight", false)], vec![], vec![], vec![], vec![]],
    );
    let err = client
        .submit_ghost(SubmitGhostRequest {
            run_id: None,
            board: r12,
        })
        .unwrap_err();
    assert!(matches!(err, AsyncPvpError::BadRequest(_)));

    server.shutdown();
}

#[test]
fn locked_24h_champion_persistence_and_mid_run_pinning_across_midnight() {
    let cat = default_pure_catalog();
    let db_path =
        std::env::temp_dir().join(format!("arena_pvp_pin_test_{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&db_path);

    // Clock starts on 2026-12-04 23:55:00 UTC.
    let day1_ts = 1_796_428_500_i64; // 2026-12-04T23:55:00Z
    let day1_key = utc_day_key_from_unix(day1_ts);
    let day2_key = next_utc_day_key(&day1_key).unwrap();
    let clock_val = Arc::new(AtomicI64::new(day1_ts));

    let champ1_id: String;
    let new_champ_board = champion_beating_boards(&cat)[0].clone();

    {
        let clock_clone = Arc::clone(&clock_val);
        let svc = Arc::new(
            AsyncPvpService::open(&db_path, cat.clone())
                .unwrap()
                .with_clock(Arc::new(move || clock_clone.load(Ordering::SeqCst))),
        );
        let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", svc).unwrap();
        let client =
            AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone()).unwrap();

        // Player A starts run on Day 1 and pins Day 1's locked Champion at Round 1.
        let pinned_run = client.start_run_pinned("run-midnight").unwrap();
        assert_eq!(pinned_run.day_key, day1_key);
        assert!(pinned_run.champion.is_seeded_default);
        assert_eq!(pinned_run.champion.player_tag, "Archon Mira");
        champ1_id = pinned_run.champion_id.clone();

        // Another player beats Day 1's Champion before midnight.
        let win = client
            .submit_crown(CrownSubmitRequest {
                day_key: day1_key.clone(),
                champion_id: champ1_id.clone(),
                run_id: Some("run-early-winner".into()),
                board: new_champ_board.clone(),
            })
            .unwrap();
        assert!(win.accepted);

        // Midnight passes! Clock moves into Day 2 (2026-12-05).
        clock_val.store(day1_ts + 600, Ordering::SeqCst);
        assert_eq!(
            utc_day_key_from_unix(clock_val.load(Ordering::SeqCst)),
            day2_key
        );

        // New runs on Day 2 automatically see Day 2's newly crowned Champion (ContenderAlpha)!
        let day2_champ = client.get_champion(None, None).unwrap();
        assert_eq!(day2_champ.champion.day_key, day2_key);
        assert_eq!(day2_champ.champion.player_tag, "ContenderAlpha");
        assert!(!day2_champ.champion.is_seeded_default);
        assert_ne!(day2_champ.champion.champion_id, champ1_id);

        // Meanwhile, Player A's in-progress run pinned to Day 1 STILL inspects & fights Day 1's
        // locked Champion (never switches mid-run!).
        let pinned_inspect = client
            .get_champion(None, Some(&pinned_run.champion_id))
            .unwrap();
        assert_eq!(pinned_inspect.champion.champion_id, champ1_id);
        assert_eq!(pinned_inspect.champion.player_tag, "Archon Mira");

        let pinned_crown = client
            .submit_crown(CrownSubmitRequest {
                day_key: pinned_run.day_key.clone(),
                champion_id: pinned_run.champion_id.clone(),
                run_id: Some(pinned_run.run_id.clone()),
                board: champion_beating_boards(&cat)[1].clone(),
            })
            .unwrap();
        assert!(pinned_crown.accepted);
        assert_eq!(pinned_crown.champion_id, champ1_id);

        // Submitting wrong champion_id for Day 2 is rejected.
        let mismatch = client
            .submit_crown(CrownSubmitRequest {
                day_key: day2_key.clone(),
                champion_id: champ1_id.clone(),
                run_id: None,
                board: new_champ_board.clone(),
            })
            .unwrap_err();
        assert!(matches!(mismatch, AsyncPvpError::BadRequest(_)));

        server.shutdown();
    }

    // Reopen the SQLite file after restart: both Day 1 and Day 2 locked champions persist identically!
    let reopened = AsyncPvpService::open(&db_path, cat).unwrap();
    let d1 = reopened.get_champion(Some(&day1_key), None).unwrap();
    let d2 = reopened.get_champion(Some(&day2_key), None).unwrap();
    assert_eq!(d1.champion.champion_id, champ1_id);
    assert_eq!(d1.champion.player_tag, "Archon Mira");
    assert_eq!(d2.champion.player_tag, "ContenderAlpha");
    assert_eq!(d2.champion.board, new_champ_board);

    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn crown_verification_top3_visibility_gate_deterministic_ranking_and_coronation() {
    let cat = default_pure_catalog();
    let winners = champion_beating_boards(&cat);
    assert_eq!(winners.len(), 4);

    let run_day = || {
        let svc = Arc::new(
            AsyncPvpService::open_in_memory(cat.clone())
                .unwrap()
                .with_fixed_day("2026-12-04")
                .unwrap()
                .with_clock(Arc::new(|| 1_796_400_000)),
        );
        let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", svc).unwrap();
        let client =
            AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone()).unwrap();

        let champ = client.get_champion(None, None).unwrap();
        assert!(!champ.champion_beaten_today);

        // 1. Before Champion defeat: Top-3 Contenders MUST be hidden!
        let before = client.get_contenders(None).unwrap();
        assert!(!before.champion_beaten_today);
        assert_eq!(before.total_contenders, 0);
        assert!(before.top3.is_empty());

        // 2. Weak losing R12 board is rejected and keeps Top-3 hidden.
        let weak_board = board(
            &cat,
            12,
            "WeakChallenger",
            [
                vec![card("Dragon Egg", false)],
                vec![],
                vec![],
                vec![],
                vec![],
            ],
        );
        let loss = client
            .submit_crown(CrownSubmitRequest {
                day_key: champ.champion.day_key.clone(),
                champion_id: champ.champion.champion_id.clone(),
                run_id: Some("run-weak".into()),
                board: weak_board,
            })
            .unwrap();
        assert!(!loss.accepted);
        assert_eq!(loss.battle_outcome, Outcome::Defeat);
        assert!(loss.contender.is_none());
        assert!(!loss.champion_beaten_today);
        assert!(loss.top3.is_empty());

        let still_hidden = client.get_contenders(None).unwrap();
        assert!(!still_hidden.champion_beaten_today);
        assert!(still_hidden.top3.is_empty());

        // 3. First winning R12 board unlocks Top-3 Contenders immediately!
        let first = client
            .submit_crown(CrownSubmitRequest {
                day_key: champ.champion.day_key.clone(),
                champion_id: champ.champion.champion_id.clone(),
                run_id: Some("run-w0".into()),
                board: winners[0].clone(),
            })
            .unwrap();
        assert!(first.accepted);
        assert_eq!(first.battle_outcome, Outcome::Victory);
        assert_eq!(first.champion_hp_remaining, 0);
        assert!(first.champion_beaten_today);
        assert_eq!(first.top3.len(), 1);
        assert_eq!(first.top3[0].rank, 1);
        assert_eq!(first.top3[0].player_tag, winners[0].player_tag);
        assert_eq!(first.top3[0].board, winners[0]);

        // 4. Submit remaining 3 winning boards (total 4 contenders -> pairwise round-robin of 6 games each).
        for (idx, w) in winners.iter().enumerate().skip(1) {
            let res = client
                .submit_crown(CrownSubmitRequest {
                    day_key: champ.champion.day_key.clone(),
                    champion_id: champ.champion.champion_id.clone(),
                    run_id: Some(format!("run-w{idx}")),
                    board: w.clone(),
                })
                .unwrap();
            assert!(res.accepted);
            assert!(res.champion_beaten_today);
            assert!(res.contender.is_some());
        }

        let after = client.get_contenders(None).unwrap();
        assert!(after.champion_beaten_today);
        assert_eq!(after.total_contenders, 4);
        assert_eq!(after.top3.len(), 3);
        for (i, c) in after.top3.iter().enumerate() {
            assert_eq!(c.rank, i + 1);
            assert_eq!(c.matches_played, 6);
            assert_eq!(c.wins + c.losses + c.draws, 6);
            assert!(c.board.card_count() > 0);
        }
        // Verify non-increasing win count ordering across Top 3.
        assert!(after.top3[0].wins >= after.top3[1].wins);
        assert!(after.top3[1].wins >= after.top3[2].wins);

        // 5. Nightly coronation crowns #1 contender deterministically for tomorrow.
        let cor = client
            .coronate(CoronationRequest {
                from_day_key: "2026-12-04".into(),
                to_day_key: None,
            })
            .unwrap();
        assert_eq!(cor.to_day_key, "2026-12-05");
        assert!(!cor.carried_over_champion);
        assert_eq!(cor.contenders_evaluated, 4);
        assert_eq!(cor.new_champion.player_tag, after.top3[0].player_tag);
        assert_eq!(cor.new_champion.board, after.top3[0].board);

        // Idempotent second coronation keeps tomorrow's locked Champion unchanged.
        let cor2 = client
            .coronate(CoronationRequest {
                from_day_key: "2026-12-04".into(),
                to_day_key: Some("2026-12-05".into()),
            })
            .unwrap();
        assert_eq!(cor2.new_champion, cor.new_champion);

        // Unbeaten day rollover carries over the champion cleanly.
        let carry = client
            .coronate(CoronationRequest {
                from_day_key: "2026-12-05".into(),
                to_day_key: Some("2026-12-06".into()),
            })
            .unwrap();
        assert!(carry.carried_over_champion);
        assert_eq!(carry.contenders_evaluated, 0);
        assert_eq!(carry.new_champion.player_tag, cor.new_champion.player_tag);
        assert_eq!(carry.new_champion.board, cor.new_champion.board);

        server.shutdown();
        (after.top3, cor.new_champion)
    };

    // Determinism check: two independent runs produce identical Top-3 standings & crowned Champion.
    let (top3_a, crowned_a) = run_day();
    let (top3_b, crowned_b) = run_day();
    let summary = |list: &[arena_of_ideas::async_pvp::ContenderRecord]| {
        list.iter()
            .map(|c| (c.rank, c.player_tag.clone(), c.wins, c.losses, c.draws))
            .collect::<Vec<_>>()
    };
    assert_eq!(summary(&top3_a), summary(&top3_b));
    assert_eq!(crowned_a.player_tag, crowned_b.player_tag);
    assert_eq!(crowned_a.board, crowned_b.board);
}

#[test]
fn offline_fallback_transparent_when_server_unreachable_or_stopped() {
    let cat = default_pure_catalog();
    let winner = champion_beating_boards(&cat)[0].clone();

    // 1. Pure offline client works end-to-end with zero server.
    let pure_offline = AsyncArenaClient::offline(cat.clone())
        .unwrap()
        .with_fixed_day("2026-12-04")
        .unwrap();
    let pinned = pure_offline.start_run_pinned("offline-run-1").unwrap();
    assert_eq!(pure_offline.last_transport(), TransportMode::OfflineOnly);
    assert_eq!(pinned.champion.player_tag, "Archon Mira");

    let g1 = pure_offline
        .fetch_ghost(1, None, Some("LocalPlayer"), None, 7)
        .unwrap();
    assert_eq!(g1.ghost.source, GhostSource::SeededFallback);
    assert!(g1.ghost.board.tier_budget_sum <= tier_budget(1));

    assert!(
        !pure_offline
            .get_contenders(None)
            .unwrap()
            .champion_beaten_today
    );

    let crown = pure_offline
        .submit_crown(CrownSubmitRequest {
            day_key: pinned.day_key.clone(),
            champion_id: pinned.champion_id.clone(),
            run_id: Some(pinned.run_id.clone()),
            board: winner.clone(),
        })
        .unwrap();
    assert!(crown.accepted);
    assert!(crown.champion_beaten_today);
    assert_eq!(crown.top3.len(), 1);
    assert_eq!(crown.top3[0].player_tag, winner.player_tag);

    // 2. Online client pointing at a server that shuts down mid-run falls back seamlessly!
    let svc = Arc::new(
        AsyncPvpService::open_in_memory(cat.clone())
            .unwrap()
            .with_fixed_day("2026-12-04")
            .unwrap(),
    );
    let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", svc).unwrap();
    let client = AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone())
        .unwrap()
        .with_timeout(Duration::from_millis(500))
        .with_fixed_day("2026-12-04")
        .unwrap();

    // Online call succeeds first.
    let online_pinned = client.start_run_pinned("hybrid-run").unwrap();
    assert_eq!(client.last_transport(), TransportMode::Online);

    // Server goes offline!
    server.shutdown();

    // Next ghost fetch & Crown fight fall back transparently without crashing gameplay!
    let fallback_ghost = client
        .fetch_ghost(5, None, Some("Player"), None, 42)
        .unwrap();
    assert_eq!(client.last_transport(), TransportMode::OfflineFallback);
    assert_eq!(fallback_ghost.ghost.round, 5);
    assert!(fallback_ghost.ghost.board.tier_budget_sum <= tier_budget(5));

    let fallback_crown = client
        .submit_crown(CrownSubmitRequest {
            day_key: online_pinned.day_key,
            champion_id: online_pinned.champion_id,
            run_id: Some(online_pinned.run_id),
            board: winner,
        })
        .unwrap();
    assert_eq!(client.last_transport(), TransportMode::OfflineFallback);
    assert!(fallback_crown.accepted);
    assert!(fallback_crown.champion_beaten_today);
    assert_eq!(fallback_crown.top3.len(), 1);
}

#[test]
fn arena_server_cli_coronate_and_status_subcommands_work() {
    let cat = default_pure_catalog();
    let db_path =
        std::env::temp_dir().join(format!("arena_pvp_cli_test_{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&db_path);

    // Seed a winning contender on 2026-12-04 directly in SQLite.
    let winner = champion_beating_boards(&cat)[0].clone();
    {
        let svc = AsyncPvpService::open(&db_path, cat.clone())
            .unwrap()
            .with_fixed_day("2026-12-04")
            .unwrap();
        let champ = svc.get_champion(Some("2026-12-04"), None).unwrap();
        let res = svc
            .submit_crown(CrownSubmitRequest {
                day_key: "2026-12-04".into(),
                champion_id: champ.champion.champion_id,
                run_id: Some("cli-run".into()),
                board: winner.clone(),
            })
            .unwrap();
        assert!(res.accepted);
    }

    let bin = env!("CARGO_BIN_EXE_arena_server");

    // 1. Run `arena_server status`.
    let status_out = Command::new(bin)
        .args([
            "status",
            "--db",
            db_path.to_str().unwrap(),
            "--day",
            "2026-12-04",
        ])
        .output()
        .expect("run arena_server status");
    assert!(
        status_out.status.success(),
        "status failed: {}",
        String::from_utf8_lossy(&status_out.stderr)
    );
    let status_json: serde_json::Value =
        serde_json::from_slice(&status_out.stdout).expect("parse status JSON");
    assert_eq!(status_json["champion_beaten_today"], true);
    assert_eq!(status_json["total_contenders"], 1);

    // 2. Run `arena_server coronate --from-day 2026-12-04 --to-day 2026-12-05`.
    let cor_out = Command::new(bin)
        .args([
            "coronate",
            "--db",
            db_path.to_str().unwrap(),
            "--from-day",
            "2026-12-04",
            "--to-day",
            "2026-12-05",
        ])
        .output()
        .expect("run arena_server coronate");
    assert!(
        cor_out.status.success(),
        "coronate failed: {}",
        String::from_utf8_lossy(&cor_out.stderr)
    );
    let cor_json: serde_json::Value =
        serde_json::from_slice(&cor_out.stdout).expect("parse coronate JSON");
    assert_eq!(cor_json["to_day_key"], "2026-12-05");
    assert_eq!(cor_json["new_champion"]["player_tag"], winner.player_tag);
    assert_eq!(cor_json["carried_over_champion"], false);

    let _ = std::fs::remove_file(&db_path);
}
