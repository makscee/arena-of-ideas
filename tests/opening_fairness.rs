//! Regression suite for `makscee/games#55`:
//! - Fair blind Round 1 opening against real round-appropriate seeded ghosts (same path as R2–7)
//! - Exact opening offers & legal 6g placements produce reachable wins and losses (no forced wins,
//!   no adaptive counter-picking)
//! - Backend seed champion and tabletop visible champion are unified and pinned per run
//! - Initial run first shop and New Run each update round, lives, and catch-up gold truthfully

use std::collections::BTreeSet;

use arena_of_ideas::async_pvp::{
    AsyncPvpService, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY,
    default_tabletop_champion_board, seeded_daily_champion, tabletop_opponent_for_round,
    tabletop_pinned_champion,
};
use arena_of_ideas::grid_cards::{GridCatalog, GridTier};
use arena_of_ideas::grid_combat::{
    BattleOutcome, CardFaceState, GRID_SLOTS, GridBoardInput, simulate,
};
use arena_of_ideas::grid_run::{
    GridRunState, MAX_ROUNDS, OwnedSlot, START_LIVES, base_allowance,
};

#[derive(Debug, Clone)]
struct LegalOpeningPlay {
    shop_pair: (usize, usize),
    grid_pair: (usize, usize),
    card_ids: (String, String),
    outcome: BattleOutcome,
}

/// Enumerates all legal 6g opening plays from the actual 4 opening R1 shop offers
/// (buying 2 distinct offers into 2 distinct grid slots, zero rerolls) against `enemy`.
fn evaluate_legal_r1_openings(
    base_run: &GridRunState,
    enemy: &GridBoardInput,
) -> Vec<LegalOpeningPlay> {
    let mut plays = Vec::new();
    let offer_count = base_run.shop.len();
    for i in 0..offer_count {
        let Some(off_i) = base_run.shop[i].as_ref() else {
            continue;
        };
        for j in (i + 1)..offer_count {
            let Some(off_j) = base_run.shop[j].as_ref() else {
                continue;
            };
            for slot_a in 0..GRID_SLOTS {
                for slot_b in 0..GRID_SLOTS {
                    if slot_a == slot_b {
                        continue;
                    }
                    let mut r = base_run.clone();
                    r.buy_to_slot(i, OwnedSlot::Grid(slot_a))
                        .expect("legal first R1 buy");
                    r.buy_to_slot(j, OwnedSlot::Grid(slot_b))
                        .expect("legal second R1 buy");
                    assert_eq!(r.gold, 0, "6g R1 allowance spent on 2 buys");
                    let you = r.to_battle_input();
                    let trace = simulate(&r.catalog, &you, enemy);
                    plays.push(LegalOpeningPlay {
                        shop_pair: (i, j),
                        grid_pair: (slot_a, slot_b),
                        card_ids: (off_i.card_id.clone(), off_j.card_id.clone()),
                        outcome: trace.outcome,
                    });
                }
            }
        }
    }
    plays
}

#[test]
fn r1_opening_offers_vs_real_blind_ghosts_are_fair_and_have_win_and_loss() {
    let catalog = GridCatalog::starter();
    let champion =
        tabletop_pinned_champion(&catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY);

    let mut seen_ghost_ids = BTreeSet::new();
    let mut seeds_with_win = 0usize;
    let mut seeds_with_loss = 0usize;
    let mut seeds_with_both = 0usize;
    let mut ghosts_with_win = BTreeSet::new();

    for seed in 1u64..=120 {
        let run = GridRunState::new(catalog.clone(), seed);
        assert_eq!(run.round, 1);
        assert_eq!(run.gold, base_allowance(1));
        assert_eq!(run.lives, START_LIVES);

        let opp = tabletop_opponent_for_round(
            &run.catalog,
            DEFAULT_POOL_VERSION,
            run.round,
            run.rng_state,
            &champion,
        );
        assert!(!opp.is_champion);
        let gid = opp.ghost_id.clone().expect("R1 opponent must be a blind ghost");
        seen_ghost_ids.insert(gid.clone());

        // Exact R1 budget: 2 Tier I, non-golden, unwarded cards (never a 6-card showcase board).
        let opp_cards: Vec<_> = opp.board.iter().flatten().collect();
        assert_eq!(
            opp_cards.len(),
            2,
            "R1 blind ghost {gid} must have 2 cards, got {}",
            opp_cards.len()
        );
        for c in opp_cards {
            let def = catalog.card(&c.card_id).expect("valid card id");
            assert_eq!(def.tier, GridTier::I, "R1 ghost must only use Tier I cards");
            assert!(!c.golden, "R1 ghost must not have Golden cards");
            assert!(!c.warded, "R1 ghost must not start Warded");
        }

        let plays = evaluate_legal_r1_openings(&run, &opp.board);
        assert_eq!(plays.len(), 6 * 72, "4 offers choose 2 * 72 ordered pairs");

        let has_win = plays.iter().any(|p| p.outcome == BattleOutcome::YouWin);
        let has_loss = plays.iter().any(|p| p.outcome == BattleOutcome::EnemyWin);
        if has_win {
            seeds_with_win += 1;
            ghosts_with_win.insert(gid);
        }
        if has_loss {
            seeds_with_loss += 1;
        }
        if has_win && has_loss {
            seeds_with_both += 1;
        }
    }

    assert_eq!(
        seen_ghost_ids.len(),
        6,
        "R1 seed sweep must exercise all 6 seeded archetype ghosts"
    );
    assert_eq!(
        ghosts_with_win.len(),
        6,
        "every single one of the 6 R1 blind ghosts must be beatable from real opening offers"
    );
    assert!(
        seeds_with_win >= 90,
        "expected >= 90/120 opening seeds to have a reachable win, got {seeds_with_win}"
    );
    assert!(
        seeds_with_loss >= 80,
        "expected >= 80/120 opening seeds to have a reachable loss (no forced wins), got {seeds_with_loss}"
    );
    assert!(
        seeds_with_both >= 60,
        "expected >= 60/120 opening seeds to have BOTH reachable win and loss from the same offers, got {seeds_with_both}"
    );
    eprintln!(
        "opening_fairness_sweep: seeds=120 with_win={seeds_with_win} with_loss={seeds_with_loss} with_both={seeds_with_both} ghosts_beatable={}/6",
        ghosts_with_win.len()
    );
}

#[test]
fn canonical_seed_has_reachable_win_and_loss_from_same_offers_and_fixed_blind_opponent() {
    let catalog = GridCatalog::starter();
    let champion =
        tabletop_pinned_champion(&catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY);

    // Both the default tabletop seed (0xA2E4_0053) and the documented playtest seed (42) must
    // have a reachable win AND a reachable loss from the exact same 4 opening offers against
    // their fixed blind R1 opponent.
    for seed in [0xA2E4_0053u64, 42u64] {
        let run = GridRunState::new(catalog.clone(), seed);
        let opp = tabletop_opponent_for_round(
            &run.catalog,
            DEFAULT_POOL_VERSION,
            run.round,
            run.rng_state,
            &champion,
        );
        let plays = evaluate_legal_r1_openings(&run, &opp.board);
        let win_play = plays
            .iter()
            .find(|p| p.outcome == BattleOutcome::YouWin)
            .unwrap_or_else(|| panic!("seed {seed} must have a reachable legal R1 win"));
        let loss_play = plays
            .iter()
            .find(|p| p.outcome == BattleOutcome::EnemyWin)
            .unwrap_or_else(|| panic!("seed {seed} must have a reachable legal R1 loss"));
        let offers: Vec<&str> = run
            .shop
            .iter()
            .flatten()
            .map(|o| o.card_id.as_str())
            .collect();
        let opp_cards: Vec<String> = opp
            .board
            .iter()
            .enumerate()
            .filter_map(|(s, c)| c.as_ref().map(|x| format!("{}@{}", x.card_id, s + 1)))
            .collect();
        eprintln!(
            "canonical_seed={seed} offers={offers:?} blind_ghost={} opp_cards={opp_cards:?} win=({}@slot {}, {}@slot {}) loss=({}@slot {}, {}@slot {})",
            opp.ghost_id.as_deref().unwrap_or("none"),
            win_play.card_ids.0,
            win_play.grid_pair.0 + 1,
            win_play.card_ids.1,
            win_play.grid_pair.1 + 1,
            loss_play.card_ids.0,
            loss_play.grid_pair.0 + 1,
            loss_play.card_ids.1,
            loss_play.grid_pair.1 + 1,
        );
    }

    let seed = 0xA2E4_0053u64;
    let run = GridRunState::new(catalog.clone(), seed);
    let opp = tabletop_opponent_for_round(
        &run.catalog,
        DEFAULT_POOL_VERSION,
        run.round,
        run.rng_state,
        &champion,
    );
    let plays = evaluate_legal_r1_openings(&run, &opp.board);

    let win_play = plays
        .iter()
        .find(|p| p.outcome == BattleOutcome::YouWin)
        .expect("canonical seed 0xA2E4_0053 must have a reachable legal R1 win");
    let loss_play = plays
        .iter()
        .find(|p| p.outcome == BattleOutcome::EnemyWin)
        .expect("canonical seed 0xA2E4_0053 must have a reachable legal R1 loss");

    // Verify non-adaptive fixed opponent: fighting with winning vs losing placements uses the
    // exact same pinned enemy board, starts 100% face-down, and preserves seat-swap symmetry.
    let mut win_run = run.clone();
    win_run
        .buy_to_slot(win_play.shop_pair.0, OwnedSlot::Grid(win_play.grid_pair.0))
        .unwrap();
    win_run
        .buy_to_slot(win_play.shop_pair.1, OwnedSlot::Grid(win_play.grid_pair.1))
        .unwrap();
    let win_trace = win_run.fight(&opp.board);
    assert_eq!(win_trace.outcome, BattleOutcome::YouWin);
    for side in 0..2 {
        for c in win_trace.frames[0].grids[side].iter().flatten() {
            assert_eq!(
                c.face,
                CardFaceState::FaceDown,
                "R1 battle frame 0 must keep all cards face-down (blind until reveal)"
            );
        }
    }
    let mirrored_win = simulate(&catalog, &opp.board, &win_run.to_battle_input());
    assert_eq!(
        mirrored_win.outcome,
        BattleOutcome::EnemyWin,
        "seat-swap symmetry must hold on real R1 opening matchup"
    );

    let mut loss_run = run.clone();
    loss_run
        .buy_to_slot(
            loss_play.shop_pair.0,
            OwnedSlot::Grid(loss_play.grid_pair.0),
        )
        .unwrap();
    loss_run
        .buy_to_slot(
            loss_play.shop_pair.1,
            OwnedSlot::Grid(loss_play.grid_pair.1),
        )
        .unwrap();
    let loss_trace = loss_run.fight(&opp.board);
    assert_eq!(loss_trace.outcome, BattleOutcome::EnemyWin);

    // Verify real R1 -> R2 life and catch-up gold updates on BOTH outcomes:
    let win_tax_bonus = if win_play.card_ids.0 == "tax_shrine" || win_play.card_ids.1 == "tax_shrine" {
        None
    } else {
        Some(base_allowance(2))
    };
    win_run.finish_battle_to_next_shop(win_trace.outcome);
    assert_eq!(win_run.round, 2);
    assert_eq!(win_run.lives, START_LIVES);
    if let Some(expected_gold) = win_tax_bonus {
        assert_eq!(win_run.gold, expected_gold);
    }

    let loss_has_tax =
        loss_play.card_ids.0 == "tax_shrine" || loss_play.card_ids.1 == "tax_shrine";
    loss_run.finish_battle_to_next_shop(loss_trace.outcome);
    assert_eq!(loss_run.round, 2);
    assert_eq!(loss_run.lives, START_LIVES - 1);
    if !loss_has_tax {
        assert_eq!(
            loss_run.gold,
            base_allowance(2) + 1,
            "R1 loss must grant +1g catch-up gold in R2 shop"
        );
    }
    let r2_opp = tabletop_opponent_for_round(
        &loss_run.catalog,
        DEFAULT_POOL_VERSION,
        loss_run.round,
        loss_run.rng_state,
        &champion,
    );
    assert!(!r2_opp.is_champion);
    assert_eq!(
        r2_opp.board.iter().flatten().count(),
        3,
        "R2 blind ghost must scale to 3 Tier I cards"
    );
}

#[test]
fn pinned_tabletop_champion_keeps_nine_card_board_and_leaves_backend_archon_mira_unchanged() {
    let catalog = GridCatalog::starter();
    let pinned =
        tabletop_pinned_champion(&catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY);
    let expected_nine = default_tabletop_champion_board();

    // Tabletop local playtest pins the 9-card champion board from e694e2968 (keeping R8 challenge intact).
    assert_eq!(pinned.board.slots, expected_nine);
    assert_eq!(pinned.board.slots.iter().flatten().count(), 9);
    assert_eq!(pinned.player_tag, "Tabletop Champion");
    assert_eq!(pinned.pool_version, DEFAULT_POOL_VERSION);
    assert!(pinned.champion_id.ends_with("-tabletop9"));

    // Backend Day-0 seed champion ("Archon Mira", 5 cards) remains unchanged and distinct.
    let service = AsyncPvpService::open_with_pool_version(
        ":memory:",
        DEFAULT_POOL_VERSION,
        catalog.clone(),
    )
    .expect("open in-memory async pvp service")
    .with_fixed_day(DEFAULT_TABLETOP_DAY_KEY)
    .expect("pin fixed day");

    let backend_resp = service
        .get_champion(
            Some(DEFAULT_TABLETOP_DAY_KEY),
            Some(DEFAULT_POOL_VERSION),
            None,
        )
        .expect("fetch backend seed champion");
    let seed_champ =
        seeded_daily_champion(&catalog, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY, 0);

    assert_eq!(backend_resp.champion.player_tag, "Archon Mira");
    assert_eq!(backend_resp.champion.board.slots, seed_champ.board.slots);
    assert_eq!(backend_resp.champion.board.slots.iter().flatten().count(), 5);
    assert_ne!(
        pinned.board.slots, backend_resp.champion.board.slots,
        "local playtest 9-card champion and backend 5-card Archon Mira are intentionally distinct"
    );

    // R1..=7 select blind ghosts; R8 selects the exact pinned 9-card champion board.
    for round in 1..MAX_ROUNDS {
        let opp = tabletop_opponent_for_round(
            &catalog,
            DEFAULT_POOL_VERSION,
            round,
            0x1234 + u64::from(round),
            &pinned,
        );
        assert!(!opp.is_champion);
        assert!(opp.ghost_id.is_some());
    }
    let r8 = tabletop_opponent_for_round(&catalog, DEFAULT_POOL_VERSION, MAX_ROUNDS, 0x9999, &pinned);
    assert!(r8.is_champion);
    assert!(r8.ghost_id.is_none());
    assert_eq!(r8.board, expected_nine);
}
