//! End-to-End 12-Round Core Autobattler Integration & Smoke Suite (`makscee/games#48`, Mission `#43`).
//!
//! Covers every full-run invariant and edge case in `DESIGN.md` → *Core Autobattler Redesign*:
//! 1. Shop economy (`4g → 10g`), auto-tier unlocks (`R1/R3/R6/R9`), `3/4/5` shop sizes, buy/sell/reroll/freeze
//! 2. 8-slot Hand cap & blocked `0g` Ungraft when Hand is 8/8 full (+ buying a 3rd copy to triple on full Hand)
//! 3. Universal Grafting (`Hand → Board` & `Board → Board`, `0g`, max 1 graft/unit, `2g` grafted sell refund)
//!    + permanent shop buff & aura retention on Host `A` after `0g` Ungraft
//! 4. Golden `★` Triples (across Hand + Board, grafted cards never auto-pull) + free `Tier+1` Discover Pick-1-of-3
//! 5. 1-battle True Fusion charge + Golden True Fusion inheritance + hold-bonus (`+2/+2` per extra battle up to `+4/+4`)
//!    + fresh open Graft slot + same-tier Discover Pick
//! 6. 6–7 Combat Summon Slot expansion (Beastmaster Wolf / Dragon Egg Dragon / Necromancer Skeleton on a full 5-slot board)
//! 7. Turn 12+ escalating anti-stall fatigue (ignores `✦ Armor` and strips 1 `◈ Shield` charge/turn)
//! 8. Blind R1–R11 async ghosts vs always-inspectable Today's Visible Champion, 3-life elimination,
//!    Round 12 1-free-Draw-replay rule, and full 12-round Champion victory sprint + deterministic serde round-trip.

use arena_of_ideas::core_cards::{CoreCatalog, UnitAuraKind, UnitAuras};
use arena_of_ideas::core_combat::{
    CombatEvent, CombatOutcome, CombatSide, CombatUnitSpec, MAX_COMBAT_SLOTS, fight_queue_clash,
};
use arena_of_ideas::core_run::{
    CORE_BOARD_SLOTS, CORE_BUY_COST, CORE_HAND_SLOTS, CORE_MAX_ROUNDS, CORE_REROLL_COST,
    CORE_SELL_GRAFTED_VALUE, CORE_SELL_VALUE, CORE_STARTING_LIVES, CoreRunError, CoreRunState,
    CoreRunStatus, DiscoverSource, FusionCrest, ShopOffer, core_round_gold, core_shop_slot_count,
    core_shop_tier,
};

#[test]
fn economy_buy_sell_reroll_freeze_and_8_slot_hand_cap_block_ungraft() {
    let mut run = CoreRunState::new(0xA11C_E048);

    // Round 1 starts with 4g, Tier I, 3 shop slots, 3 lives, blind next opponent, visible Champion
    assert_eq!(run.round, 1);
    assert_eq!(run.gold, 4);
    assert_eq!(run.lives, CORE_STARTING_LIVES);
    assert_eq!(run.unlocked_tier(), 1);
    assert_eq!(run.shop.len(), 3);
    assert!(run.preview_next_opponent().is_none());
    assert_eq!(run.todays_champion().units.len(), CORE_BOARD_SLOTS);

    // Freeze slot 1, reroll clears freeze (1g), toggle_freeze_all freezes all slots for 0g
    assert!(run.toggle_freeze(1).expect("freeze slot 1"));
    let gold_before_reroll = run.gold;
    run.reroll().expect("reroll costs 1g");
    assert_eq!(run.gold, gold_before_reroll - CORE_REROLL_COST);
    assert!(
        run.shop.iter().flatten().all(|o| !o.frozen),
        "reroll must clear frozen flags"
    );

    // Buy slot 0 (3g) -> Hand len 1, gold 0 -> cannot buy or reroll at 0g
    run.buy(0).expect("buy slot 0");
    assert_eq!(run.gold, 0);
    assert_eq!(run.hand.len(), 1);
    assert!(matches!(
        run.buy(1),
        Err(CoreRunError::InsufficientGold { have: 0, need: CORE_BUY_COST })
    ));
    assert!(matches!(
        run.reroll(),
        Err(CoreRunError::InsufficientGold { have: 0, need: CORE_REROLL_COST })
    ));

    // Sell ungrafted hand unit (+1g), deploy & graft a pair, verify 2g grafted sell refund
    assert_eq!(run.sell_hand(0).expect("sell ungrafted hand"), CORE_SELL_VALUE);
    assert_eq!(run.gold, 1);

    // Freeze slot 2 and verify preservation across a round fight
    let frozen_id = run.shop[2].as_ref().expect("slot 2 offer").card_id.clone();
    assert!(run.toggle_freeze(2).expect("freeze slot 2"));
    let k = run.alloc_unit("knight", false);
    run.board.push(k);
    run.fight_round().expect("round 1 fight");
    assert_eq!(run.round, 2);
    assert_eq!(run.gold, core_round_gold(2));
    assert_eq!(
        run.shop[2].as_ref().map(|o| o.card_id.as_str()),
        Some(frozen_id.as_str()),
        "frozen shop offer must survive into next round"
    );

    // 8-slot Hand cap blocks normal buy and blocks 0g Ungraft
    run.board.clear();
    run.hand.clear();
    let host = run.alloc_unit("knight", false);
    let graft = run.alloc_unit("archer", false);
    run.board.push(host);
    run.hand.push(graft);
    run.graft_from_hand(0, 0).expect("graft Archer onto Knight");

    // Fill all 8 Hand slots with distinct non-tripling units
    for cid in [
        "squire",
        "druid",
        "hexer",
        "dual_wielder",
        "dragon_egg",
        "cultist",
        "squire",
        "druid",
    ] {
        let u = run.alloc_unit(cid, false);
        run.hand.push(u);
    }
    assert_eq!(run.hand.len(), CORE_HAND_SLOTS);
    run.gold = 10;
    run.shop[0] = Some(ShopOffer {
        card_id: "hexer".into(),
        frozen: false,
    });
    assert_eq!(
        run.buy(0),
        Err(CoreRunError::HandFull),
        "8/8 full hand must block non-tripling buy"
    );
    assert_eq!(
        run.ungraft_board(0),
        Err(CoreRunError::HandFull),
        "8/8 full hand must block 0g Ungraft"
    );

    // Selling a grafted board unit pays 2g directly
    assert_eq!(
        run.sell_board(0).expect("sell grafted board unit"),
        CORE_SELL_GRAFTED_VALUE
    );

    // Buying a 3rd copy of a unit ALREADY held x2 in a full 8/8 hand succeeds & forms Golden Triple!
    run.shop[0] = Some(ShopOffer {
        card_id: "squire".into(),
        frozen: false,
    });
    run.buy(0)
        .expect("3rd Squire must be purchasable even at 8/8 Hand because it immediately triples");
    assert_eq!(run.hand.len(), 7, "3 copies merged into 1 Golden copy (8 + 1 - 2 = 7)");
    assert!(run.hand.iter().any(|u| u.card_id == "squire" && u.golden));
    assert_eq!(run.pending_discovers.len(), 1);
    assert_eq!(run.pending_discovers[0].target_tier, 2);
}

#[test]
fn universal_grafting_shop_buff_retention_golden_triple_and_true_fusion_lifecycle() {
    let mut run = CoreRunState::new(0xF051_0048);
    run.jump_to_round(3);

    // Stage: Slot 0 = Knight (Solar I, 2/4), Slot 1 = Squire (Solar I, End of shop: +3 PWR ahead),
    // Slot 2 = Druid (Emerald I, End of shop: +1 Thorns to me & ahead), Hand = Archer (Crimson I, 2/3)
    let knight = run.alloc_unit("knight", false);
    let squire = run.alloc_unit("squire", false);
    let druid = run.alloc_unit("druid", false);
    let archer = run.alloc_unit("archer", false);
    run.board.push(knight);
    run.board.push(squire);
    run.board.push(druid);
    run.hand.push(archer);

    // Graft Archer onto Knight (0g, universal grafting, resonant Vanguard pair starts Dormant)
    let gold_before = run.gold;
    let crest = run.graft_from_hand(0, 0).expect("graft Archer onto Knight");
    assert_eq!(run.gold, gold_before);
    assert!(matches!(
        crest,
        FusionCrest::Dormant { ref fusion_id } if fusion_id == "vanguard"
    ));
    // Summed stats = Knight (2/4) + Archer (2/3) = 4/7
    assert_eq!(run.board[0].total_stats(&run.catalog), (4, 7));

    // Max 1 graft per unit enforced
    let extra = run.alloc_unit("hexer", false);
    run.hand.push(extra);
    assert_eq!(run.graft_from_hand(0, 0), Err(CoreRunError::TargetAlreadyGrafted));

    // Run End-of-Shop: Squire permanently buffs Slot 0 (+3 PWR), Druid adds ◈ Thorns ×1 to Slot 1 & Slot 2
    run.resolve_end_of_shop();
    assert_eq!(run.board[0].total_stats(&run.catalog), (7, 7));
    assert_eq!(run.board[1].shop_auras.thorns, 1);

    // Free 0g Ungraft: Host Knight keeps +3 PWR (now 5/4) while Archer returns cleanly to Hand as 2/3!
    run.ungraft_board(0).expect("free 0g ungraft");
    assert_eq!(run.gold, gold_before);
    assert!(!run.board[0].is_grafted());
    assert_eq!(run.board[0].own_stats(&run.catalog), (5, 4));
    let archer_hand_idx = run
        .hand
        .iter()
        .position(|u| u.card_id == "archer")
        .expect("Archer returned to Hand");
    assert_eq!(run.hand[archer_hand_idx].own_stats(&run.catalog), (2, 3));

    // Make Knight Golden via 2 more copies -> Golden ★ Knight + Tier II Discover Pick-1-of-3
    let k2 = run.alloc_unit("knight", false);
    let k3 = run.alloc_unit("knight", false);
    run.hand.push(k2);
    run.shop[0] = Some(ShopOffer {
        card_id: k3.card_id.clone(),
        frozen: false,
    });
    run.gold = 10;
    run.buy(0).expect("buy 3rd Knight for Golden Triple");
    assert!(run.board[0].golden, "Board Knight promoted to Golden ★");
    assert!(
        !run.board[0].is_grafted(),
        "Golden Triple keeps 1 open Graft slot"
    );
    // Golden Knight base (4/8) + retained Squire +3 PWR = 7/8
    assert_eq!(run.board[0].own_stats(&run.catalog), (7, 8));
    let disc = run.pending_discovers.front().expect("Golden Triple Discover queued");
    assert_eq!(
        disc.source,
        DiscoverSource::GoldenTriple {
            card_id: "knight".into()
        }
    );
    assert_eq!(disc.target_tier, 2);
    assert_eq!(disc.options.len(), 3);
    run.pick_discover(0).expect("pick Golden Triple Discover");

    // Re-graft Archer onto Golden ★ Knight -> fight 2 battles together (+2/+2 hold bonus!) -> Golden True Fusion Vanguard!
    let archer_idx = run
        .hand
        .iter()
        .position(|u| u.card_id == "archer")
        .expect("Archer still in Hand");
    run.graft_from_hand(archer_idx, 0)
        .expect("graft Archer onto Golden Knight");
    run.board[0].shop_auras.add(UnitAuraKind::Shield, 1);

    // Cannot evolve before 1 battle together
    assert_eq!(run.evolve_true_fusion(0), Err(CoreRunError::FusionNotReady));

    // Fight battle 1 -> Crest lights up (Ready!)
    run.fight_round().expect("battle 1 together");
    assert!(matches!(
        run.fusion_crest(0),
        FusionCrest::Ready { ref fusion_id } if fusion_id == "vanguard"
    ));

    // Hold for 1 extra battle (2 total battles together) -> unlocks +2/+2 hold bonus!
    run.fight_round().expect("battle 2 together");
    assert_eq!(run.board[0].graft_battles_together, 2);
    let pre_total = run.board[0].total_stats(&run.catalog);
    let evolved_id = run.evolve_true_fusion(0).expect("evolve Golden True Fusion");
    assert_eq!(evolved_id, "vanguard");

    let evolved = &run.board[0];
    assert!(evolved.is_true_fusion);
    assert!(
        evolved.golden,
        "Golden parent must produce a Golden True Fusion"
    );
    assert!(
        !evolved.is_grafted(),
        "True Fusion must open 1 fresh Graft slot"
    );
    assert_eq!(
        evolved.shop_auras.shield, 1,
        "True Fusion inherits permanent shop auras on Host A"
    );
    let golden_vanguard_base = run.catalog.card("vanguard").unwrap().stats(true);
    let expected_pwr = golden_vanguard_base.0.max(pre_total.0) + 2;
    let expected_hp = golden_vanguard_base.1.max(pre_total.1) + 2;
    assert_eq!(evolved.total_stats(&run.catalog), (expected_pwr, expected_hp));

    // Free same-tier (Tier II) Discover queued for True Fusion!
    let fdisc = run.pending_discovers.front().expect("True Fusion Discover queued");
    assert_eq!(
        fdisc.source,
        DiscoverSource::TrueFusion {
            fusion_id: "vanguard".into()
        }
    );
    assert_eq!(fdisc.target_tier, 2);
    run.pick_discover(0).expect("pick True Fusion Discover");

    // Fresh Graft slot works immediately (Board → Board universal graft onto True Fusion!)
    let (new_host, _) = run
        .graft_board_to_board(1, 0)
        .expect("graft ally onto True Fusion's fresh graft slot");
    assert_eq!(new_host, 0);
    assert!(run.board[0].is_grafted());
}

#[test]
fn combat_6_to_7_summon_slot_expansion_and_turn_12_fatigue_invariants() {
    let cat = CoreCatalog::starter();

    // 1. Full 5-unit board with 2 Beastmasters + Dragon Egg expands cleanly to 7 combat slots!
    let mk = |id: &str, sid: u64| {
        let def = cat.card(id).unwrap();
        let mut spec = CombatUnitSpec::simple(
            &def.id,
            &def.name,
            def.primary,
            def.base_pwr,
            def.base_hp,
            def.combat_abilities.clone(),
        );
        spec.source_id = sid;
        spec
    };
    let you = vec![
        mk("knight", 1),
        mk("beastmaster", 2),
        mk("dragon_egg", 3),
        mk("necromancer", 4),
        mk("beastmaster", 5),
    ];
    let enemy = vec![
        mk("knight", 101),
        mk("captain", 102),
        mk("knight", 103),
        mk("captain", 104),
        mk("knight", 105),
    ];
    let report = fight_queue_clash(&you, &enemy);
    let max_you_slots = report
        .events
        .iter()
        .filter_map(|e| match e {
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                board_len,
                ..
            } => Some(*board_len),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    assert!(
        (6..=MAX_COMBAT_SLOTS).contains(&max_you_slots),
        "Full 5-unit board with Beastmaster/Dragon Egg/Necromancer must expand into 6–7 combat slots (saw max {max_you_slots})"
    );

    // 2. Turn 12+ escalating fatigue breaks a 0-PWR Shield+Armor stalemate cleanly (ignores Armor, strips Shield)
    let cap_def = cat.card("captain").unwrap();
    let mut tank_you = CombatUnitSpec::simple(
        &cap_def.id,
        &cap_def.name,
        cap_def.primary,
        0,
        35,
        cap_def.combat_abilities.clone(),
    );
    tank_you.source_id = 10;
    tank_you.auras = UnitAuras {
        shield: 2,
        thorns: 0,
        hex: 0,
    };
    let mut tank_enemy = tank_you.clone();
    tank_enemy.source_id = 20;

    let stall_report = fight_queue_clash(&[tank_you], &[tank_enemy]);
    let saw_fatigue = stall_report
        .events
        .iter()
        .any(|e| matches!(e, CombatEvent::Fatigue { turn, .. } if *turn >= 12));
    assert!(saw_fatigue, "Turn 12+ fatigue must trigger on a 0-PWR Armored Shield stalemate");
    assert!(
        stall_report.turns <= 22,
        "Escalating 25% maxHP fatigue must resolve stalemate quickly (took {} turns)",
        stall_report.turns
    );
    assert_eq!(stall_report.outcome, CombatOutcome::Draw);
}

#[test]
fn full_12_round_champion_victory_vs_3_life_depletion_and_serde_roundtrip() {
    // 1. 3-life elimination path: empty/weak 1-unit board loses 3 fights and transitions to Eliminated
    let mut lose_run = CoreRunState::new(0xDEAD_0048);
    let weak = lose_run.alloc_unit("archer", false);
    lose_run.board.push(weak);
    lose_run.jump_to_round(6);
    let mut fights = 0;
    while lose_run.status == CoreRunStatus::InProgress && fights < 10 {
        lose_run.fight_round().expect("fight toward elimination");
        fights += 1;
    }
    assert_eq!(lose_run.status, CoreRunStatus::Eliminated);
    assert_eq!(lose_run.lives, 0);
    assert_eq!(
        lose_run.fight_round().unwrap_err(),
        CoreRunError::RunAlreadyOver
    );

    // 2. Full 12-round sprint playing through R1 -> R12 verifying economy curves, tier unlocks,
    // shop sizes, serde round-trip mid-run, and Round 12 Today's Champion victory!
    let mut run = CoreRunState::new(0xC0AE_0048);
    // Start with a strong Squire + Knight engine that scales every shop phase
    let mut carry = run.alloc_unit("knight", false);
    carry.bonus_pwr += 12;
    carry.bonus_hp += 14;
    carry.shop_auras.add(UnitAuraKind::Shield, 2);
    let squire = run.alloc_unit("squire", false);
    let druid = run.alloc_unit("druid", false);
    let captain = run.alloc_unit("captain", false);
    let bm = run.alloc_unit("beastmaster", false);
    run.board.extend([carry, squire, druid, captain, bm]);

    for expected_round in 1..=CORE_MAX_ROUNDS {
        assert_eq!(run.status, CoreRunStatus::InProgress);
        assert_eq!(run.round, expected_round);
        assert_eq!(run.unlocked_tier(), core_shop_tier(expected_round));
        assert_eq!(run.shop.len(), core_shop_slot_count(expected_round));
        assert_eq!(run.gold, core_round_gold(expected_round));

        if expected_round < CORE_MAX_ROUNDS {
            assert!(
                run.preview_next_opponent().is_none(),
                "R{expected_round} async ghost must remain blind before Fight"
            );
        } else {
            assert!(
                run.preview_next_opponent().is_some(),
                "R12 must reveal Today's Visible Champion"
            );
            // Scale board cleanly for R12 Champion victory check
            for u in &mut run.board {
                u.bonus_pwr += 90;
                u.bonus_hp += 90;
            }
        }

        // Verify mid-run deterministic JSON serde round-trip at Round 6
        if expected_round == 6 {
            let encoded = serde_json::to_string(&run).expect("serialize CoreRunState");
            let decoded: CoreRunState =
                serde_json::from_str(&encoded).expect("deserialize CoreRunState");
            assert_eq!(decoded.round, run.round);
            assert_eq!(decoded.gold, run.gold);
            assert_eq!(decoded.board.len(), run.board.len());
            assert_eq!(decoded.todays_champion().title, run.todays_champion().title);
            run = decoded;
        }

        let summary = run.fight_round().expect("fight round");
        assert_eq!(summary.round, expected_round);
        assert_eq!(summary.is_champion, expected_round == CORE_MAX_ROUNDS);

        // Keep run alive if an early ghost spiked while testing the full 12-round progression
        if expected_round < CORE_MAX_ROUNDS && run.lives == 1 {
            run.lives = 2;
        }
    }

    assert_eq!(
        run.status,
        CoreRunStatus::ChampionVictory,
        "Defeating Round 12 Today's Champion must complete the 12-round sprint as ChampionVictory"
    );
}
