//! Integration tests for Arena of Ideas 3×3 Flip-Reveal Chain Grid Async PvP backend & client
//! (`makscee/games#50` §5, Slice 2 `makscee/games#52`).
//!
//! Covers:
//! 1. 3×3 `GridBoardSnapshot` validation, UTC day-key calendar math & custom catalog support.
//! 2. Strict `pool_version` ghost isolation + fresh-rotation (`< 20` player ghosts) deterministic
//!    6-archetype bot seeding over real HTTP + SQLite.
//! 3. Pinning `(pool_version, champion_id)` at Round 1 across UTC midnight AND pool rollover,
//!    with retired definitions preserved permanently in immutable `card_archive`.
//! 4. Round 8 Crown Fight verification (`grid_combat::simulate`), Top-3 visibility gate (hidden
//!    before first defeat, visible after), deterministic pairwise Contender standings & coronation.
//! 5. Seamless `AsyncArenaClient` offline-only & unreachable-server transparent fallback.
//! 6. `arena_server` CLI (`status` & `coronate`) subcommands.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use arena_of_ideas::async_pvp::{
    AsyncArenaClient, AsyncPvpError, AsyncPvpServerHandle, AsyncPvpService, CoronationRequest,
    CrownSubmitRequest, DEFAULT_POOL_VERSION, GhostSource, GridBoardSnapshot, SubmitGhostRequest,
    TransportMode, default_grid_catalog, next_utc_day_key, parse_utc_day_key, prev_utc_day_key,
    seeded_daily_champion, utc_day_key_from_unix, verify_crown_victory,
};
use arena_of_ideas::grid_cards::{GridCatalog, SKELETON_TOKEN_ID};
use arena_of_ideas::grid_combat::{BattleOutcome, GridBoardInput, GridSlotInput, simulate};

fn grid(entries: &[(usize, GridSlotInput)]) -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    for (slot, item) in entries {
        b[*slot] = Some(item.clone());
    }
    b
}

fn snap(
    catalog: &GridCatalog,
    round: u32,
    pool_version: &str,
    tag: &str,
    entries: &[(usize, GridSlotInput)],
) -> GridBoardSnapshot {
    GridBoardSnapshot::from_slots(round, pool_version, grid(entries), catalog, tag)
        .expect("test snapshot must be valid")
}

/// Strong Round 8 counter-boards that deterministically defeat the seeded Day-0 Champion ("Archon Mira").
/// Champion layout: (0) Pyromancer, (1) Bastion, (4) Golden Sun Idol, (5) Vampire, (7) Aegis Pulse.
fn champion_beating_boards(catalog: &GridCatalog) -> Vec<GridBoardSnapshot> {
    let champ = seeded_daily_champion(catalog, DEFAULT_POOL_VERSION, "2026-12-12", 0);

    let candidates = vec![
        // 1. Surgical Inquisitor + Golden Assassin + Golden Pyromancer counter
        snap(
            catalog,
            8,
            DEFAULT_POOL_VERSION,
            "ContenderAlpha",
            &[
                (0, GridSlotInput::golden("pyromancer")),
                (1, GridSlotInput::golden("inquisitor")),
                (2, GridSlotInput::golden("cinder")),
                (4, GridSlotInput::golden("assassin")),
                (7, GridSlotInput::golden("war_horn")),
                (8, GridSlotInput::golden("pyromancer")),
            ],
        ),
        // 2. Poison + Alchemist + Purifier control board
        snap(
            catalog,
            8,
            DEFAULT_POOL_VERSION,
            "ContenderBeta",
            &[
                (0, GridSlotInput::golden("venom_vial")),
                (1, GridSlotInput::golden("alchemist")),
                (2, GridSlotInput::golden("pyromancer")),
                (4, GridSlotInput::golden("thorn_wall")),
                (6, GridSlotInput::golden("hermit")),
                (8, GridSlotInput::golden("vampire")),
            ],
        ),
        // 3. Golden Necromancer + Golden Soul Furnace + War Horn burst
        snap(
            catalog,
            8,
            DEFAULT_POOL_VERSION,
            "ContenderGamma",
            &[
                (0, GridSlotInput::golden("war_horn")),
                (2, GridSlotInput::golden("pyromancer")),
                (4, GridSlotInput::golden("necromancer")),
                (6, GridSlotInput::golden("vampire")),
                (8, GridSlotInput::golden("soul_furnace")),
            ],
        ),
        // 4. Golden Sun Idol + Golden Bastion + Golden Aegis Pulse + Clockmaker
        snap(
            catalog,
            8,
            DEFAULT_POOL_VERSION,
            "ContenderDelta",
            &[
                (0, GridSlotInput::golden("cinder")),
                (1, GridSlotInput::golden("bastion")),
                (3, GridSlotInput::golden("sun_idol")),
                (4, GridSlotInput::golden("clockmaker")),
                (6, GridSlotInput::golden("pyromancer")),
                (8, GridSlotInput::golden("aegis_pulse")),
            ],
        ),
    ];

    for b in &candidates {
        let v = verify_crown_victory(catalog, b, &champ.board).expect("verify crown");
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
fn protocol_validation_utc_calendar_and_grid_snapshot_guards() {
    let cat = default_grid_catalog();

    // UTC calendar math across leap years and year boundaries.
    assert_eq!(utc_day_key_from_unix(0), "1970-01-01");
    assert_eq!(next_utc_day_key("2024-02-28").unwrap(), "2024-02-29");
    assert_eq!(next_utc_day_key("2024-02-29").unwrap(), "2024-03-01");
    assert_eq!(next_utc_day_key("2026-02-28").unwrap(), "2026-03-01");
    assert_eq!(next_utc_day_key("2026-12-31").unwrap(), "2027-01-01");
    assert_eq!(prev_utc_day_key("2027-01-01").unwrap(), "2026-12-31");
    assert!(parse_utc_day_key("2026-02-29").is_err());
    assert!(parse_utc_day_key("not-a-date").is_err());

    // Empty 3x3 board rejected.
    let empty = GridBoardSnapshot {
        round: 1,
        pool_version: DEFAULT_POOL_VERSION.into(),
        slots: Default::default(),
        player_tag: "   ".into(),
    };
    assert!(matches!(
        empty.validate_for_range(&cat, 1, 8),
        Err(AsyncPvpError::EmptyBoard)
    ));

    // Tier-locked card rejected (Tier III Aegis Pulse on Round 1).
    let locked = GridBoardSnapshot {
        round: 1,
        pool_version: DEFAULT_POOL_VERSION.into(),
        slots: grid(&[(0, GridSlotInput::base("aegis_pulse"))]),
        player_tag: "Cheater".into(),
    };
    assert!(matches!(
        locked.validate_for_range(&cat, 1, 8),
        Err(AsyncPvpError::CardTierLocked { round: 1, .. })
    ));

    // Non-shop token (Skeleton) disallowed in snapshot.
    let tok = GridBoardSnapshot {
        round: 4,
        pool_version: DEFAULT_POOL_VERSION.into(),
        slots: grid(&[(0, GridSlotInput::base(SKELETON_TOKEN_ID))]),
        player_tag: "TokenHax".into(),
    };
    assert!(matches!(
        tok.validate_for_range(&cat, 1, 8),
        Err(AsyncPvpError::TokenCardDisallowed(_))
    ));

    // Unknown card rejected.
    let unknown = GridBoardSnapshot {
        round: 1,
        pool_version: DEFAULT_POOL_VERSION.into(),
        slots: grid(&[(0, GridSlotInput::base("not_a_real_card"))]),
        player_tag: "Tester".into(),
    };
    assert!(matches!(
        unknown.validate_for_range(&cat, 1, 8),
        Err(AsyncPvpError::UnknownCard(_))
    ));
}

#[test]
fn http_ghosts_r1_to_r7_fresh_rotation_bot_seeding_and_pool_isolation() {
    let cat = default_grid_catalog();
    let svc = Arc::new(
        AsyncPvpService::open_in_memory(cat.clone())
            .unwrap()
            .with_fixed_day("2026-12-12")
            .unwrap(),
    );
    let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", Arc::clone(&svc)).unwrap();
    let client = AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone()).unwrap();

    // 1. Health check over HTTP.
    let health = client.check_remote_health().unwrap();
    assert_eq!(health.status, "ok");
    assert_eq!(health.day_key, "2026-12-12");
    assert_eq!(health.pool_version, DEFAULT_POOL_VERSION);
    assert_eq!(client.last_transport(), TransportMode::Online);

    // 2. Fresh rotation (< 20 player ghosts): Rounds 1..=7 auto-seed compatible deterministic
    //    6-archetype bot ghosts strictly within `pool_version`.
    for r in 1..=7 {
        let resp = client
            .fetch_ghost(r, Some(DEFAULT_POOL_VERSION), None, Some("Alice"), None, u64::from(r))
            .unwrap();
        assert_eq!(client.last_transport(), TransportMode::Online);
        assert_eq!(resp.ghost.source, GhostSource::SeededBot);
        assert_eq!(resp.ghost.round, r);
        assert_eq!(resp.ghost.pool_version, DEFAULT_POOL_VERSION);
        assert!(resp.auto_seeded_bots_active);
        assert!(resp.pool_size >= 6, "6 archetype bots seeded for R{r}");
        let trace = simulate(&cat, &resp.ghost.board.slots, &resp.ghost.board.slots);
        assert_eq!(trace.outcome, BattleOutcome::Draw, "mirror fight must Draw");
    }

    // 3. Submit two Round 3 player ghosts (2 cards vs 5 cards) and verify matching & self-exclusion.
    let r3_small = snap(
        &cat,
        3,
        DEFAULT_POOL_VERSION,
        "SmallBoard",
        &[
            (0, GridSlotInput::base("pyromancer")),
            (4, GridSlotInput::base("sun_idol")),
        ],
    );
    let r3_large = snap(
        &cat,
        3,
        DEFAULT_POOL_VERSION,
        "LargeBoard",
        &[
            (0, GridSlotInput::base("pyromancer")),
            (1, GridSlotInput::base("bastion")),
            (2, GridSlotInput::base("cinder")),
            (4, GridSlotInput::base("sun_idol")),
            (5, GridSlotInput::base("vampire")),
        ],
    );
    let s1 = client
        .submit_ghost(SubmitGhostRequest {
            run_id: Some("run-s".into()),
            board: r3_small.clone(),
        })
        .unwrap();
    assert!(s1.stored);
    assert_eq!(s1.card_count, 2);

    let s2 = client
        .submit_ghost(SubmitGhostRequest {
            run_id: Some("run-l".into()),
            board: r3_large.clone(),
        })
        .unwrap();
    assert!(s2.stored);
    assert_eq!(s2.card_count, 5);

    let m_large = client
        .fetch_ghost(3, Some(DEFAULT_POOL_VERSION), Some(5), Some("Caller"), Some("run-c"), 0)
        .unwrap();
    assert_eq!(m_large.ghost.source, GhostSource::PlayerPool);
    assert_eq!(m_large.ghost.player_tag, "LargeBoard");
    assert_eq!(m_large.ghost.board, r3_large);

    let m_small = client
        .fetch_ghost(3, Some(DEFAULT_POOL_VERSION), Some(2), Some("Caller"), Some("run-c"), 0)
        .unwrap();
    assert_eq!(m_small.ghost.source, GhostSource::PlayerPool);
    assert_eq!(m_small.ghost.player_tag, "SmallBoard");
    assert_eq!(m_small.ghost.board, r3_small);

    // Self-exclusion skips LargeBoard and returns SmallBoard.
    let ex = client
        .fetch_ghost(3, Some(DEFAULT_POOL_VERSION), Some(5), Some("LargeBoard"), Some("run-l"), 0)
        .unwrap();
    assert_eq!(ex.ghost.player_tag, "SmallBoard");

    // 4. Pool rollover to `grid-v2` (retiring `cinder`): strict `pool_version` isolation ensures
    //    `grid-v2` NEVER receives `grid-v1` player ghosts, and auto-seeds compatible `grid-v2` bots!
    let v2_cards = cat
        .cards
        .iter()
        .filter(|c| c.id != "cinder")
        .cloned()
        .collect();
    let v2_cat = GridCatalog::from_cards(v2_cards);
    svc.rotate_pool("grid-v2", v2_cat).unwrap();

    let v2_ghost = client
        .fetch_ghost(3, Some("grid-v2"), None, Some("Caller"), None, 0)
        .unwrap();
    assert_eq!(v2_ghost.ghost.pool_version, "grid-v2");
    assert_eq!(v2_ghost.ghost.source, GhostSource::SeededBot);
    assert_eq!(v2_ghost.player_pool_size, 0, "grid-v1 player ghosts must not bleed into grid-v2");
    for s in v2_ghost.ghost.board.slots.iter().flatten() {
        assert_ne!(s.card_id, "cinder", "retired card must not appear in grid-v2 bots");
    }

    // Meanwhile, retired `cinder` remains permanently archived in `card_archive` for `grid-v1`!
    let archived_v1 = svc.archived_catalog(DEFAULT_POOL_VERSION).unwrap();
    assert!(archived_v1.card("cinder").is_some(), "card_archive preserves retired definitions");

    // Round 8 board rejected on /ghosts with HTTP 400 (NOT swallowed as offline fallback!).
    let r8 = snap(
        &cat,
        8,
        DEFAULT_POOL_VERSION,
        "WrongEndpoint",
        &[(0, GridSlotInput::base("pyromancer"))],
    );
    let err = client
        .submit_ghost(SubmitGhostRequest {
            run_id: None,
            board: r8,
        })
        .unwrap_err();
    assert!(matches!(err, AsyncPvpError::BadRequest(_)));

    server.shutdown();
}

#[test]
fn pinned_pool_version_and_champion_survive_midnight_and_pool_rollover() {
    let cat = default_grid_catalog();
    let db_path =
        std::env::temp_dir().join(format!("arena_grid_pvp_pin_{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&db_path);

    let day1_ts = 1_796_428_500_i64; // 2026-12-04T23:55:00Z
    let day1_key = utc_day_key_from_unix(day1_ts);
    let day2_key = next_utc_day_key(&day1_key).unwrap();
    let clock_val = Arc::new(AtomicI64::new(day1_ts));

    let champ1_id: String;
    let winners = champion_beating_boards(&cat);
    let new_champ_board = winners[0].clone();

    {
        let clock_clone = Arc::clone(&clock_val);
        let svc = Arc::new(
            AsyncPvpService::open(&db_path, cat.clone())
                .unwrap()
                .with_clock(Arc::new(move || clock_clone.load(Ordering::SeqCst))),
        );
        let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", Arc::clone(&svc)).unwrap();
        let client =
            AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone()).unwrap();

        // Player A starts run on Day 1 under `grid-v1` and pins `(pool_version, champion_id)`.
        let pinned_run = client.start_run_pinned("run-midnight").unwrap();
        assert_eq!(pinned_run.day_key, day1_key);
        assert_eq!(pinned_run.pool_version, DEFAULT_POOL_VERSION);
        assert!(pinned_run.champion.is_seeded_default);
        assert_eq!(pinned_run.champion.player_tag, "Archon Mira");
        champ1_id = pinned_run.champion_id.clone();

        // Another player beats Day 1's Champion before midnight.
        let win = client
            .submit_crown(CrownSubmitRequest {
                day_key: day1_key.clone(),
                pool_version: DEFAULT_POOL_VERSION.into(),
                champion_id: champ1_id.clone(),
                run_id: Some("run-early-winner".into()),
                board: new_champ_board.clone(),
            })
            .unwrap();
        assert!(win.accepted);

        // Midnight passes AND a new pool `grid-v2` (retiring `cinder`) rolls out!
        clock_val.store(day1_ts + 600, Ordering::SeqCst);
        let v2_cat = GridCatalog::from_cards(
            cat.cards.iter().filter(|c| c.id != "cinder").cloned().collect(),
        );
        svc.rotate_pool("grid-v2", v2_cat).unwrap();

        // New runs immediately pin `grid-v2` on Day 2!
        let new_run = client.start_run_pinned("run-day2-v2").unwrap();
        assert_eq!(new_run.day_key, day2_key);
        assert_eq!(new_run.pool_version, "grid-v2");
        assert_ne!(new_run.champion_id, champ1_id);

        // Player A's in-progress run pinned to `(grid-v1, champ1_id)` STILL inspects & verifies
        // against Day 1's `grid-v1` Champion using archived definitions (even with retired `cinder`!).
        let pinned_inspect = client
            .get_champion(None, None, Some(&pinned_run.champion_id))
            .unwrap();
        assert_eq!(pinned_inspect.champion.champion_id, champ1_id);
        assert_eq!(pinned_inspect.champion.pool_version, DEFAULT_POOL_VERSION);

        let pinned_crown = client
            .submit_crown(CrownSubmitRequest {
                day_key: pinned_run.day_key.clone(),
                pool_version: pinned_run.pool_version.clone(),
                champion_id: pinned_run.champion_id.clone(),
                run_id: Some(pinned_run.run_id.clone()),
                board: winners[0].clone(), // contains `cinder`, retired in grid-v2!
            })
            .unwrap();
        assert!(pinned_crown.accepted);
        assert_eq!(pinned_crown.champion_id, champ1_id);

        server.shutdown();
    }

    // Reopen SQLite after restart: Day 1 champion & archived `grid-v1` catalog persist intact!
    let reopened = AsyncPvpService::open(&db_path, cat).unwrap();
    let d1 = reopened
        .get_champion(Some(&day1_key), Some(DEFAULT_POOL_VERSION), None)
        .unwrap();
    let d2_v1 = reopened
        .get_champion(Some(&day2_key), Some(DEFAULT_POOL_VERSION), None)
        .unwrap();
    assert_eq!(d1.champion.champion_id, champ1_id);
    assert_eq!(d2_v1.champion.player_tag, "ContenderAlpha");
    assert_eq!(d2_v1.champion.board, new_champ_board);

    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn crown_verification_top3_visibility_gate_deterministic_ranking_and_coronation() {
    let cat = default_grid_catalog();
    let winners = champion_beating_boards(&cat);
    assert_eq!(winners.len(), 4);

    let run_day = || {
        let svc = Arc::new(
            AsyncPvpService::open_in_memory(cat.clone())
                .unwrap()
                .with_fixed_day("2026-12-12")
                .unwrap()
                .with_clock(Arc::new(|| 1_797_000_000)),
        );
        let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", svc).unwrap();
        let client =
            AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone()).unwrap();

        let champ = client.get_champion(None, None, None).unwrap();
        assert!(!champ.champion_beaten_today);

        // 1. Before Champion defeat: Top-3 Contenders MUST be hidden!
        let before = client.get_contenders(None, None).unwrap();
        assert!(!before.champion_beaten_today);
        assert_eq!(before.total_contenders, 0);
        assert!(before.top3.is_empty());

        // 2. Weak losing R8 board is rejected and keeps Top-3 hidden.
        let weak_board = snap(
            &cat,
            8,
            DEFAULT_POOL_VERSION,
            "WeakChallenger",
            &[(0, GridSlotInput::base("apprentice"))],
        );
        let loss = client
            .submit_crown(CrownSubmitRequest {
                day_key: champ.champion.day_key.clone(),
                pool_version: DEFAULT_POOL_VERSION.into(),
                champion_id: champ.champion.champion_id.clone(),
                run_id: Some("run-weak".into()),
                board: weak_board,
            })
            .unwrap();
        assert!(!loss.accepted);
        assert_eq!(loss.battle_outcome, BattleOutcome::EnemyWin);
        assert!(loss.contender.is_none());
        assert!(!loss.champion_beaten_today);
        assert!(loss.top3.is_empty());

        // 3. First winning R8 board unlocks Top-3 Contenders immediately!
        let first = client
            .submit_crown(CrownSubmitRequest {
                day_key: champ.champion.day_key.clone(),
                pool_version: DEFAULT_POOL_VERSION.into(),
                champion_id: champ.champion.champion_id.clone(),
                run_id: Some("run-w0".into()),
                board: winners[0].clone(),
            })
            .unwrap();
        assert!(first.accepted);
        assert_eq!(first.battle_outcome, BattleOutcome::YouWin);
        assert!(first.champion_beaten_today);
        assert_eq!(first.top3.len(), 1);
        assert_eq!(first.top3[0].rank, 1);

        // 4. Submit remaining 3 winning boards -> pairwise round-robin (6 games each).
        for (idx, w) in winners.iter().enumerate().skip(1) {
            let res = client
                .submit_crown(CrownSubmitRequest {
                    day_key: champ.champion.day_key.clone(),
                    pool_version: DEFAULT_POOL_VERSION.into(),
                    champion_id: champ.champion.champion_id.clone(),
                    run_id: Some(format!("run-w{idx}")),
                    board: w.clone(),
                })
                .unwrap();
            assert!(res.accepted);
            assert!(res.contender.is_some());
        }

        let after = client.get_contenders(None, None).unwrap();
        assert!(after.champion_beaten_today);
        assert_eq!(after.total_contenders, 4);
        assert_eq!(after.top3.len(), 3);
        for (i, c) in after.top3.iter().enumerate() {
            assert_eq!(c.rank, i + 1);
            assert_eq!(c.matches_played, 6);
            assert_eq!(c.wins + c.losses + c.draws, 6);
        }
        assert!(after.top3[0].wins >= after.top3[1].wins);
        assert!(after.top3[1].wins >= after.top3[2].wins);

        // 5. Nightly coronation crowns #1 contender deterministically & idempotently.
        let cor = client
            .coronate(CoronationRequest {
                from_day_key: "2026-12-12".into(),
                to_day_key: None,
                pool_version: Some(DEFAULT_POOL_VERSION.into()),
            })
            .unwrap();
        assert_eq!(cor.to_day_key, "2026-12-13");
        assert!(!cor.carried_over_champion);
        assert_eq!(cor.contenders_evaluated, 4);
        assert_eq!(cor.new_champion.player_tag, after.top3[0].player_tag);

        let cor2 = client
            .coronate(CoronationRequest {
                from_day_key: "2026-12-12".into(),
                to_day_key: Some("2026-12-13".into()),
                pool_version: Some(DEFAULT_POOL_VERSION.into()),
            })
            .unwrap();
        assert_eq!(cor2.new_champion, cor.new_champion);

        let carry = client
            .coronate(CoronationRequest {
                from_day_key: "2026-12-13".into(),
                to_day_key: Some("2026-12-14".into()),
                pool_version: Some(DEFAULT_POOL_VERSION.into()),
            })
            .unwrap();
        assert!(carry.carried_over_champion);
        assert_eq!(carry.new_champion.player_tag, cor.new_champion.player_tag);

        server.shutdown();
        (after.top3, cor.new_champion)
    };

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
    let cat = default_grid_catalog();
    let winner = champion_beating_boards(&cat)[0].clone();

    let pure_offline = AsyncArenaClient::offline(cat.clone())
        .unwrap()
        .with_fixed_day("2026-12-12")
        .unwrap();
    let pinned = pure_offline.start_run_pinned("offline-run-1").unwrap();
    assert_eq!(pure_offline.last_transport(), TransportMode::OfflineOnly);
    assert_eq!(pinned.champion.player_tag, "Archon Mira");

    let g1 = pure_offline
        .fetch_ghost(1, Some(DEFAULT_POOL_VERSION), None, Some("LocalPlayer"), None, 7)
        .unwrap();
    assert_eq!(g1.ghost.source, GhostSource::SeededBot);

    let crown = pure_offline
        .submit_crown(CrownSubmitRequest {
            day_key: pinned.day_key.clone(),
            pool_version: pinned.pool_version.clone(),
            champion_id: pinned.champion_id.clone(),
            run_id: Some(pinned.run_id.clone()),
            board: winner.clone(),
        })
        .unwrap();
    assert!(crown.accepted);

    // Online client falls back transparently after server shuts down mid-run.
    let svc = Arc::new(
        AsyncPvpService::open_in_memory(cat.clone())
            .unwrap()
            .with_fixed_day("2026-12-12")
            .unwrap(),
    );
    let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", svc).unwrap();
    let client = AsyncArenaClient::online_with_fallback(server.base_url(), cat.clone())
        .unwrap()
        .with_timeout(Duration::from_millis(500))
        .with_fixed_day("2026-12-12")
        .unwrap();

    let online_pinned = client.start_run_pinned("hybrid-run").unwrap();
    assert_eq!(client.last_transport(), TransportMode::Online);
    server.shutdown();

    let fallback_ghost = client
        .fetch_ghost(5, Some(DEFAULT_POOL_VERSION), None, Some("Player"), None, 42)
        .unwrap();
    assert_eq!(client.last_transport(), TransportMode::OfflineFallback);
    assert_eq!(fallback_ghost.ghost.round, 5);

    let fallback_crown = client
        .submit_crown(CrownSubmitRequest {
            day_key: online_pinned.day_key,
            pool_version: online_pinned.pool_version,
            champion_id: online_pinned.champion_id,
            run_id: Some(online_pinned.run_id),
            board: winner,
        })
        .unwrap();
    assert_eq!(client.last_transport(), TransportMode::OfflineFallback);
    assert!(fallback_crown.accepted);
}

#[test]
fn arena_server_cli_coronate_and_status_subcommands_work() {
    let cat = default_grid_catalog();
    let db_path =
        std::env::temp_dir().join(format!("arena_grid_pvp_cli_{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&db_path);

    let winner = champion_beating_boards(&cat)[0].clone();
    {
        let svc = AsyncPvpService::open(&db_path, cat.clone())
            .unwrap()
            .with_fixed_day("2026-12-12")
            .unwrap();
        let champ = svc
            .get_champion(Some("2026-12-12"), Some(DEFAULT_POOL_VERSION), None)
            .unwrap();
        let res = svc
            .submit_crown(CrownSubmitRequest {
                day_key: "2026-12-12".into(),
                pool_version: DEFAULT_POOL_VERSION.into(),
                champion_id: champ.champion.champion_id,
                run_id: Some("cli-run".into()),
                board: winner.clone(),
            })
            .unwrap();
        assert!(res.accepted);
    }

    let bin = env!("CARGO_BIN_EXE_arena_server");
    let status_out = Command::new(bin)
        .args([
            "status",
            "--db",
            db_path.to_str().unwrap(),
            "--day",
            "2026-12-12",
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
    assert_eq!(status_json["pool_version"], DEFAULT_POOL_VERSION);

    let cor_out = Command::new(bin)
        .args([
            "coronate",
            "--db",
            db_path.to_str().unwrap(),
            "--from-day",
            "2026-12-12",
            "--to-day",
            "2026-12-13",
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
    assert_eq!(cor_json["to_day_key"], "2026-12-13");
    assert_eq!(cor_json["new_champion"]["player_tag"], winner.player_tag);
    assert_eq!(cor_json["carried_over_champion"], false);

    let _ = std::fs::remove_file(&db_path);
}
