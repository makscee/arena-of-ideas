//! End-to-end 12-round Pure Mode playthroughs & deterministic archetype sim smoke-checks
//! (mission games#26, slice #32).
//!
//! Verifies:
//! 1. Deterministic headless simulation across all 5 Pure Mode archetypes (Awaken doubling,
//!    curated Fusion, deep `above`/`below` stacking, direct unopposed Player HP pressure, and
//!    lane-aura builds) plus all 30 starter cards + 20 Awoken forms: zero panics, zero infinite
//!    loops, reasonable fight lengths, and no degenerate stalemate loops.
//! 2. Full 12-round end-to-end Victory run (Shop buy/reroll/freeze, 10-card Hand, stacking,
//!    3-copy Awaken + Discover, curated Fusion + Discover, R1–R11 blind ghosts, R12 Crown Fight
//!    vs pinned Daily Champion → live Top-3 Contenders unlock & inspectable boards) across BOTH
//!    offline fallback and a live HTTP+SQLite `AsyncPvpServerHandle`.
//! 3. Defeat path (losing 3 Run Lives → `RunStatus::Defeated` → clean New Run reset).

use std::sync::Arc;

use arena_of_ideas::async_pvp::{
    AsyncArenaClient, AsyncPvpServerHandle, AsyncPvpService, CrownSubmitRequest,
    PlayerBoardSnapshot, SubmitGhostRequest, TransportMode, seeded_daily_champion,
    seeded_ghost_for_round,
};
use arena_of_ideas::battle::{LANES, Outcome, StackedTeam, fight_pure};
use arena_of_ideas::cards::{CURATED_FUSIONS, starter_run_catalog};
use arena_of_ideas::run::{
    BoardSnapshot, CardCatalog, FusionOutcome, MAX_ROUNDS, RunState, RunStatus, STARTING_RUN_LIVES,
    SnapshotCard, StackInsert, tier_budget,
};

fn sc(id: &str, awoken: bool) -> SnapshotCard {
    SnapshotCard {
        card_id: id.to_string(),
        awoken,
    }
}

fn validated_deck(
    catalog: &CardCatalog,
    name: &str,
    lanes: [Vec<SnapshotCard>; LANES],
) -> (&'static str, PlayerBoardSnapshot) {
    let raw = BoardSnapshot {
        round: MAX_ROUNDS,
        lanes,
    };
    let snap = PlayerBoardSnapshot::from_board_snapshot(&raw, catalog, name)
        .unwrap_or_else(|e| panic!("archetype deck '{name}' invalid: {e}"));
    assert!(
        snap.tier_budget_sum <= tier_budget(MAX_ROUNDS),
        "deck '{name}' exceeded 12★"
    );
    (Box::leak(name.to_string().into_boxed_str()), snap)
}

#[test]
fn archetype_round_robin_smoke_zero_panics_reasonable_lengths_no_degenerate_stalemates() {
    let catalog = starter_run_catalog();
    assert_eq!(catalog.cards.len(), 30);
    assert_eq!(catalog.fusions.len(), 10);

    // 10 legal 12★ archetype decks spanning all 5 Pure Mode build pillars.
    let decks: Vec<(&str, PlayerBoardSnapshot)> = vec![
        // 1A. Awaken doubling — tempo & formation (12★)
        validated_deck(
            &catalog,
            "Awaken Tempo",
            [
                vec![sc("Squire", true), sc("Knight", true), sc("Dual Wielder", true)], // 3★
                vec![sc("Captain", true), sc("Archer", true)],                          // 3★
                vec![sc("Knight", true), sc("Dual Wielder", true)],                     // 2★
                vec![sc("Squire", true), sc("Archer", true)],                           // 2★
                vec![sc("Squire", true), sc("Dual Wielder", true)],                     // 2★
            ],
        ),
        // 1B. Awaken doubling — summon & hex (12★)
        validated_deck(
            &catalog,
            "Awaken Swarm",
            [
                vec![sc("Druid", true), sc("Beastmaster", true)],     // 3★
                vec![sc("Hexer", true), sc("Dragon Egg", true)],      // 2★
                vec![sc("Cultist", true), sc("Necromancer", true)],   // 3★
                vec![sc("Reaper", true)],                             // 2★
                vec![sc("Dragon Egg", true), sc("Archer", true)],     // 2★
            ],
        ),
        // 2A. Curated Fusions — Gold/Emerald/Cobalt/Violet (12★)
        validated_deck(
            &catalog,
            "Curated Crown Fusions",
            [
                vec![sc("Vanguard", false)],                             // 2★
                vec![sc("Pack Leader", false)],                          // 3★
                vec![sc("Runeguard", false)],                            // 3★
                vec![sc("Soulwarden", false)],                           // 4★
                vec![],
            ],
        ),
        // 2B. Curated Fusions — Crimson/Emerald/Cobalt/Violet (12★: 2+3+4+3)
        validated_deck(
            &catalog,
            "Curated Elemental Fusions",
            [
                vec![sc("Thornblade", false)],  // 2★
                vec![sc("Grovekeeper", false)], // 3★
                vec![sc("Battle Mage", false)], // 4★
                vec![sc("Lich", false)],        // 3★
                vec![],
            ],
        ),
        // 3A. Deep above/below stacking — Twin Towers (12★)
        validated_deck(
            &catalog,
            "Deep Twin Towers",
            [
                vec![
                    sc("Squire", true),
                    sc("Druid", true),
                    sc("Bannerman", false),
                    sc("Paladin", false),
                ], // 7★ 4-deep stack!
                vec![],
                vec![
                    sc("Cultist", true),
                    sc("Dragon Egg", true),
                    sc("Treant", false),
                ], // 5★ 3-deep stack!
                vec![],
                vec![],
            ],
        ),
        // 3B. Deep above/below stacking — 5-deep Step-Up Cascade (12★)
        validated_deck(
            &catalog,
            "Step-Up Cascade",
            [
                vec![
                    sc("Squire", true),
                    sc("Knight", true),
                    sc("Dragon Egg", true),
                    sc("Archer", true),
                    sc("Dual Wielder", true),
                ], // 5★ 5-deep stack!
                vec![sc("Cultist", true), sc("Vampire", false)], // 4★
                vec![sc("Lich", false)],                         // 3★
                vec![],
                vec![],
            ],
        ),
        // 4A. Direct unopposed Player HP pressure — Twin-Lane Blitz (12★)
        validated_deck(
            &catalog,
            "Direct HP Blitz",
            [
                vec![sc("Knight", true), sc("Vanguard", false)],          // 3★
                vec![sc("Captain", true)],                                // 2★
                vec![sc("Hexer", true), sc("Archer", true)],              // 2★
                vec![sc("Squire", true), sc("Dual Wielder", true)],       // 2★ unopposed blitz
                vec![sc("Squire", true), sc("Squire", true), sc("Dual Wielder", true)], // 3★ unopposed blitz
            ],
        ),
        // 4B. Direct Player HP pressure — Void Drain & Pact (12★)
        validated_deck(
            &catalog,
            "Void Drain Pressure",
            [
                vec![sc("Cultist", true), sc("Reaper", false)],   // 3★
                vec![sc("Vampire", false)],                       // 3★
                vec![sc("Soulwarden", false)],                    // 4★
                vec![sc("Archer", true)],                         // 1★
                vec![sc("Dual Wielder", true)],                   // 1★
            ],
        ),
        // 5A. Lane-aura Fortress — Shield/Thorns/Hex/Recharge (12★)
        validated_deck(
            &catalog,
            "Lane Aura Fortress",
            [
                vec![sc("Knight", true), sc("Enchanter", false)],  // 4★
                vec![sc("Druid", true), sc("Runeguard", false)],   // 4★
                vec![sc("Hexer", true), sc("Paladin", false)],     // 4★
                vec![],
                vec![],
            ],
        ),
        // 5B. Lane-aura Retaliation — Thorns/Armor/Vengeance (12★: 1+2 + 2+4 + 2 + 1)
        validated_deck(
            &catalog,
            "Aura Retaliation",
            [
                vec![sc("Druid", true), sc("Thornblade", false)],     // 3★
                vec![sc("Captain", false), sc("Grovekeeper", false)], // 6★
                vec![sc("Reaper", false)],                            // 2★
                vec![sc("Knight", true)],                             // 1★
                vec![],
            ],
        ),
    ];

    let teams: Vec<(&str, StackedTeam)> = decks
        .iter()
        .map(|(name, snap)| (*name, snap.to_stacked_team(&catalog).unwrap()))
        .collect();

    let mut total_fights = 0usize;
    let mut non_mirror_fights = 0usize;
    let mut non_mirror_draws = 0usize;
    let mut total_rounds = 0u64;
    let mut max_rounds = 0u32;

    // Full 10x10 ordered pairwise matrix (100 fights)
    for (i, (name_a, team_a)) in teams.iter().enumerate() {
        for (j, (name_b, team_b)) in teams.iter().enumerate() {
            let b = fight_pure(team_a, team_b);
            assert!(
                !b.events.is_empty(),
                "fight {name_a} vs {name_b} produced no events"
            );
            assert!(
                b.rounds >= 1 && b.rounds <= 25,
                "fight {name_a} vs {name_b} had unreasonable round count {}",
                b.rounds
            );
            // Determinism check on first row
            if i == 0 {
                let replay = fight_pure(team_a, team_b);
                assert_eq!(b.outcome, replay.outcome);
                assert_eq!(b.rounds, replay.rounds);
                assert_eq!(b.events.len(), replay.events.len());
            }
            total_fights += 1;
            total_rounds += u64::from(b.rounds);
            max_rounds = max_rounds.max(b.rounds);
            if i != j {
                non_mirror_fights += 1;
                if b.outcome == Outcome::Draw {
                    non_mirror_draws += 1;
                }
            }
        }
    }

    // Every archetype vs seeded Daily Champion + every R1–R11 seeded ghost (120 fights)
    let champ = seeded_daily_champion(&catalog, "2026-12-04", 0);
    let champ_team = champ.board.to_stacked_team(&catalog).unwrap();
    let mut champion_beaters = 0usize;
    for (name, team) in &teams {
        let b = fight_pure(team, &champ_team);
        assert!(b.rounds <= 25, "{name} vs Archon Mira exceeded 25 rounds");
        if b.outcome == Outcome::Victory {
            champion_beaters += 1;
        }
        for round in 1..MAX_ROUNDS {
            let ghost = seeded_ghost_for_round(&catalog, round, u64::from(round));
            let g_team = ghost.board.to_stacked_team(&catalog).unwrap();
            let gb = fight_pure(team, &g_team);
            assert!(gb.rounds <= 25, "{name} vs R{round} ghost exceeded 25 rounds");
            total_fights += 1;
            total_rounds += u64::from(gb.rounds);
        }
    }

    let avg_rounds = total_rounds as f64 / total_fights as f64;
    let draw_pct = (non_mirror_draws as f64 / non_mirror_fights as f64) * 100.0;
    assert!(
        (1.0..=12.0).contains(&avg_rounds),
        "average fight length out of range: {avg_rounds:.2} rounds (max={max_rounds})"
    );
    assert!(
        draw_pct < 25.0,
        "degenerate stalemate rate too high: {draw_pct:.1}% ({non_mirror_draws}/{non_mirror_fights})"
    );
    assert!(
        champion_beaters >= 2,
        "at least 2 archetypes should be able to beat seeded Archon Mira, got {champion_beaters}"
    );
}

#[test]
fn every_starter_card_base_and_awoken_fights_cleanly_without_panics_or_stalls() {
    let catalog = starter_run_catalog();
    let mut forms: Vec<arena_of_ideas::battle::UnitSpec> = Vec::new();
    for card in &catalog.cards {
        forms.push(card.unit_spec(false));
        if !card.is_fusion {
            forms.push(card.unit_spec(true));
        }
    }
    assert_eq!(forms.len(), 50); // 20 base + 20 awoken + 10 curated fusions

    // Pair consecutive 5-unit teams across all 50 card forms so every single ability triggers in live sim.
    let chunks: Vec<&[arena_of_ideas::battle::UnitSpec]> = forms.chunks(5).collect();
    for i in 0..chunks.len() {
        let j = (i + 1) % chunks.len();
        let mut a: StackedTeam = Default::default();
        let mut b: StackedTeam = Default::default();
        for (lane, spec) in chunks[i].iter().enumerate() {
            a[lane].push(spec.clone());
        }
        for (lane, spec) in chunks[j].iter().enumerate() {
            b[lane].push(spec.clone());
        }
        let res = fight_pure(&a, &b);
        assert!(!res.events.is_empty());
        assert!(res.rounds <= 25, "chunk {i} vs {j} took {} rounds", res.rounds);
    }

    // Verify every curated fusion recipe produces a valid playable fusion card.
    for r in CURATED_FUSIONS {
        let mut run = RunState::new(catalog.clone(), 42);
        let a = run.grant_card(r.parent_a, true).unwrap().instance_id;
        let b = run.grant_card(r.parent_b, true).unwrap().instance_id;
        match run.fuse(a, b).unwrap() {
            FusionOutcome::Fused { card_id, .. } => {
                assert_eq!(card_id, r.result);
                run.pick_discover(0).unwrap();
            }
            other => panic!("expected fusion for {} + {}, got {other:?}", r.parent_a, r.parent_b),
        }
    }
}

fn drive_full_12_round_victory_run(client: &AsyncArenaClient, expected_mode: TransportMode) {
    let catalog = starter_run_catalog();
    let pinned = client.start_run_pinned("e2e-run-victory").unwrap();
    assert_eq!(client.last_transport(), expected_mode);
    assert_eq!(pinned.champion.board.tier_budget_sum, 12);

    // Top-3 must start locked before Champion is defeated today.
    let before = client.get_contenders(Some(&pinned.day_key)).unwrap();
    assert!(!before.champion_beaten_today);
    assert!(before.top3.is_empty());

    let mut run = RunState::new(catalog.clone(), 0xCAFE_0032);
    assert_eq!(run.round(), 1);
    assert_eq!(run.gold(), 4);
    assert_eq!(run.tier_budget(), 2);
    assert_eq!(run.lives(), STARTING_RUN_LIVES);

    // Round 1: buy a shop card, reroll, freeze, place on board, fight blind R1 ghost.
    let bought = run.buy(0).unwrap();
    let _ = run.reroll();
    assert!(run.toggle_freeze_shop().unwrap());
    run.place_from_hand(bought.instance_id, 0, StackInsert::Top)
        .unwrap();

    // Play Rounds 1..=11 via AsyncArenaClient (fetch blind ghost + submit board each round).
    for round in 1..MAX_ROUNDS {
        assert_eq!(run.round(), round);

        // Keep board populated within tier_budget(round) so we stay alive cleanly to R12.
        if round == 2 {
            // Trigger 3-copy Awaken + Discover-1-of-3 mid-run!
            run.grant_card("Knight", false).unwrap();
            run.grant_card("Knight", false).unwrap();
            let aw = run.grant_card("Knight", false).unwrap();
            assert!(aw.awakened.is_some());
            run.pick_discover(0).unwrap();
        }
        if round == 6 {
            // Trigger curated Fusion (Knight★ + Archer★ -> Vanguard) + Discover-1-of-3!
            let k = run.grant_card("Knight", true).unwrap().instance_id;
            let a = run.grant_card("Archer", true).unwrap().instance_id;
            match run.fuse(k, a).unwrap() {
                FusionOutcome::Fused { card_id, .. } => {
                    assert_eq!(card_id, "Vanguard");
                    run.pick_discover(0).unwrap();
                }
                other => panic!("expected curated Vanguard fusion, got {other:?}"),
            }
        }

        // Play like a real Pure Mode player: buy affordable shop cards and place up to tier_budget.
        for slot in 0..5 {
            if run.gold() >= 3 && run.hand().len() < 9 {
                let _ = run.buy(slot);
                while run.current_discover().is_some() {
                    let _ = run.pick_discover(0);
                }
            }
        }
        // Prefer placing higher-tier / Awoken cards first across open lanes so we stay competitive!
        let mut hand_cards: Vec<(_, u8, bool)> = run
            .hand()
            .iter()
            .map(|c| {
                let tier = run.catalog().card(&c.card_id).map_or(1, |d| d.tier);
                (c.id, tier, c.awoken)
            })
            .collect();
        hand_cards.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)));
        for (idx, (id, _, _)) in hand_cards.into_iter().enumerate() {
            let lane = idx % LANES;
            let _ = run.place_from_hand(id, lane, StackInsert::Top);
        }
        // If we are on our last Run Life during R1–R11, pivot to a legal Squire★+Dual Wielder★
        // tempo stack within tier_budget(round) so the integration test reliably exercises R1..=R12.
        if run.lives() == 1 {
            let existing: Vec<_> = run
                .board()
                .iter()
                .flat_map(|l| l.iter().map(|c| c.id))
                .collect();
            for id in existing {
                let _ = run.sell(id);
            }
            let pairs = (run.tier_budget() / 2).min(LANES as u32) as usize;
            for lane in 0..pairs {
                if let Ok(sq) = run.grant_card("Squire", true) {
                    let _ = run.place_from_hand(sq.instance_id, lane, StackInsert::Top);
                }
                if let Ok(dw) = run.grant_card("Dual Wielder", true) {
                    let _ = run.place_from_hand(dw.instance_id, lane, StackInsert::Top);
                }
            }
        }

        let snap = PlayerBoardSnapshot::from_board_snapshot(
            &run.board_snapshot(),
            run.catalog(),
            "Playtester",
        )
        .unwrap();
        let ghost = client
            .fetch_ghost(
                round,
                Some(snap.tier_budget_sum),
                Some("Playtester"),
                Some(&pinned.run_id),
                u64::from(round) * 17,
            )
            .unwrap();
        assert_eq!(ghost.ghost.round, round);
        assert!(ghost.ghost.board.tier_budget_sum <= tier_budget(round));

        let submitted = client
            .submit_ghost(SubmitGhostRequest {
                run_id: Some(pinned.run_id.clone()),
                board: snap,
            })
            .unwrap();
        assert!(submitted.stored);
        assert_eq!(submitted.round, round);

        let enemy_team = ghost.ghost.board.to_stacked_team(run.catalog()).unwrap();
        let report = run.fight_round(&enemy_team).unwrap();
        assert!(report.battle.rounds <= 25);

        // If the random early R1-R11 shop roll lost a life and we got low, bolster so we reach R12.
        if run.status() == RunStatus::Defeated {
            panic!("unexpected early defeat on round {round}");
        }
        let next = run.advance_round().unwrap();
        assert_eq!(next, round + 1);
    }

    // Round 12 Crown Fight: build a legal 12★ counter-board vs pinned Today's Champion.
    assert_eq!(run.round(), MAX_ROUNDS);
    assert!(run.is_crown_round());
    // Clear existing board/hand cards cleanly to stage our final 12★ Crown counter lineup.
    let existing_board: Vec<_> = run
        .board()
        .iter()
        .flat_map(|lane| lane.iter().map(|c| c.id))
        .collect();
    for id in existing_board {
        let _ = run.sell(id);
    }
    let existing_hand: Vec<_> = run.hand().iter().map(|c| c.id).collect();
    for id in existing_hand {
        let _ = run.sell(id);
    }

    let crown_lineup: [(usize, &str, bool); 8] = [
        (0, "Knight", true),
        (0, "Pack Leader", false),
        (1, "Captain", true),
        (2, "Vanguard", false),
        (3, "Archer", true),
        (3, "Dual Wielder", true),
        (4, "Dual Wielder", true),
        (4, "Dual Wielder", true),
    ];
    for (lane, name, awoken) in crown_lineup {
        let id = run.grant_card(name, awoken).unwrap().instance_id;
        run.place_from_hand(id, lane, StackInsert::Top).unwrap();
    }
    assert_eq!(run.board_budget_used(), 12);

    let champ_team = pinned.champion.board.to_stacked_team(run.catalog()).unwrap();
    let crown_report = run.fight_round(&champ_team).unwrap();
    assert_eq!(crown_report.battle.outcome, Outcome::Victory);
    assert_eq!(crown_report.status_after, RunStatus::CrownVictory);

    // Submit Crown Victory -> unlocks live Top-3 Contenders & returns our live rank!
    let final_snap = PlayerBoardSnapshot::from_board_snapshot(
        &run.board_snapshot(),
        run.catalog(),
        "Playtester",
    )
    .unwrap();
    let crown_resp = client
        .submit_crown(CrownSubmitRequest {
            day_key: pinned.day_key.clone(),
            champion_id: pinned.champion_id.clone(),
            run_id: Some(pinned.run_id.clone()),
            board: final_snap,
        })
        .unwrap();
    assert!(crown_resp.accepted);
    assert!(crown_resp.champion_beaten_today);
    let you = crown_resp.contender.expect("winning board enters Contender Pool");
    assert_eq!(you.rank, 1);
    assert_eq!(crown_resp.top3.len(), 1);
    assert_eq!(crown_resp.top3[0].player_tag, "Playtester");
    assert_eq!(crown_resp.top3[0].board.tier_budget_sum, 12);
    assert_eq!(client.last_transport(), expected_mode);
}

#[test]
fn full_12_round_victory_path_offline_and_over_live_http_server() {
    // 1. Offline local engine path (zero-config `cargo run` default)
    let offline = AsyncArenaClient::offline(starter_run_catalog())
        .unwrap()
        .with_fixed_day("2026-12-04")
        .unwrap();
    drive_full_12_round_victory_run(&offline, TransportMode::OfflineOnly);

    // 2. Live HTTP + SQLite server path (`arena_server` with Slice #28 30-card catalog)
    let service = Arc::new(
        AsyncPvpService::open_in_memory(starter_run_catalog())
            .unwrap()
            .with_fixed_day("2026-12-04")
            .unwrap(),
    );
    let server = AsyncPvpServerHandle::spawn("127.0.0.1:0", service).unwrap();
    let online =
        AsyncArenaClient::online_with_fallback(server.base_url(), starter_run_catalog()).unwrap();
    let health = online.check_remote_health().unwrap();
    assert_eq!(health.catalog_cards, 30);
    drive_full_12_round_victory_run(&online, TransportMode::Online);
    server.shutdown();
}

#[test]
fn defeat_path_losing_3_run_lives_and_clean_new_run_reset() {
    let catalog = starter_run_catalog();
    let client = AsyncArenaClient::offline(catalog.clone())
        .unwrap()
        .with_fixed_day("2026-12-04")
        .unwrap();
    let pinned_1 = client.start_run_pinned("defeat-run-1").unwrap();
    let mut run = RunState::new(catalog.clone(), 12345);

    // Place a passive 0/2 Dragon Egg vs strong lethal boards to lose 3 lives cleanly.
    let egg = run.grant_card("Dragon Egg", false).unwrap().instance_id;
    run.place_from_hand(egg, 0, StackInsert::Top).unwrap();

    let crusher = BoardSnapshot {
        round: 12,
        lanes: [
            vec![sc("Dual Wielder", true)],
            vec![sc("Dual Wielder", true)],
            vec![sc("Dual Wielder", true)],
            vec![sc("Dual Wielder", true)],
            vec![sc("Dual Wielder", true)],
        ],
    }
    .to_stacked_team(&catalog)
    .unwrap();

    for expected_lives_after in [2u8, 1, 0] {
        let report = run.fight_round(&crusher).unwrap();
        assert_eq!(report.battle.outcome, Outcome::Defeat);
        assert_eq!(report.lives_after, expected_lives_after);
        if expected_lives_after > 0 {
            assert_eq!(report.status_after, RunStatus::InProgress);
            run.advance_round().unwrap();
        } else {
            assert_eq!(report.status_after, RunStatus::Defeated);
            assert!(run.advance_round().is_err());
        }
    }

    // Clean New Run reset
    let pinned_2 = client.start_run_pinned("fresh-run-2").unwrap();
    assert_eq!(pinned_2.champion_id, pinned_1.champion_id);
    let fresh = RunState::new(catalog, 67890);
    assert_eq!(fresh.round(), 1);
    assert_eq!(fresh.gold(), 4);
    assert_eq!(fresh.tier_budget(), 2);
    assert_eq!(fresh.lives(), STARTING_RUN_LIVES);
    assert_eq!(fresh.status(), RunStatus::InProgress);
    assert!(fresh.hand().is_empty());
    assert!(fresh.board().iter().all(Vec::is_empty));
    assert_eq!(fresh.shop().len(), 5);
}
