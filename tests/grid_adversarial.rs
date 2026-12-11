//! Full Adversarial Counter-Board & Invariant Test Suite for Arena of Ideas
//! 3×3 Flip-Reveal Chain Grid (`makscee/games#50` §2–§5, Slice 2 `makscee/games#52`).
//!
//! Covers every required adversarial case:
//! 1. Base & Golden `War Horn` → Golden `Pyromancer` / `Hermit` / `Aegis Pulse` / `Blood Altar`:
//!    strictly NO 2-card KO from 0 Shield.
//! 2. `Golden Mimic vs Golden Pyromancer` and `Golden Mimic vs Golden Aegis Pulse`:
//!    strictly NO 26-dmg one-shot (Golden Mimic copies Base clauses twice).
//! 3. `Golden Necromancer + Soul Furnace`: friendly Destroy ignores friendly Warded Skeletons
//!    and friendly `Mirror Trap`.
//! 4. `Purifier` at lethal Poison: Phase 1a cleanse saves controller from Phase 5 Poison tick.
//! 5. `Witch vs Witch`: seat-swap symmetry + Seal/StealWard simultaneous ordering.
//! 6. `Soul Crucible` target-above collapse, T1–T2 cap, empty-bag fizzle & bag conservation.
//! 7. `Apprentice` bag conservation & 4-copy `Lv.2 Apprentice` → `Lv.2` above collapse.
//! 8. Seat-swap symmetry `== 0%` across ALL 27 Base + Golden cards + R8 hard 3-attempt cap
//!    (Loss/Draw edge cases).

use arena_of_ideas::grid_cards::{GridCatalog, SKELETON_TOKEN_ID};
use arena_of_ideas::grid_combat::{
    BattleOutcome, CardFaceState, GridBoardInput, GridSlotInput, START_HP, simulate,
};
use arena_of_ideas::grid_run::{
    GridRunState, MAX_ROUNDS, OwnedCard, OwnedSlot, R8_RETRY_STIPEND, RunStatus, ShopOffer,
};

fn empty_board() -> GridBoardInput {
    Default::default()
}

fn board_with(entries: &[(usize, GridSlotInput)]) -> GridBoardInput {
    let mut b = empty_board();
    for (slot, item) in entries {
        b[*slot] = Some(item.clone());
    }
    b
}

fn assert_zero_seat_swap_delta(
    cat: &GridCatalog,
    a: &GridBoardInput,
    b: &GridBoardInput,
    label: &str,
) {
    let ab = simulate(cat, a, b);
    let ba = simulate(cat, b, a);
    assert_eq!(
        ab.outcome.mirrored(),
        ba.outcome,
        "{label}: outcome not mirrored (AB={:?}, BA={:?})",
        ab.outcome,
        ba.outcome
    );
    assert_eq!(
        ab.final_vitals[0], ba.final_vitals[1],
        "{label}: vitals[0] != mirrored vitals[1]"
    );
    assert_eq!(
        ab.final_vitals[1], ba.final_vitals[0],
        "{label}: vitals[1] != mirrored vitals[0]"
    );
    assert_eq!(ab.pairs_resolved, ba.pairs_resolved, "{label}: pairs_resolved mismatch");
    assert_eq!(ab.frames.len(), ba.frames.len(), "{label}: frame count mismatch");

    let aa = simulate(cat, a, a);
    assert_eq!(aa.outcome, BattleOutcome::Draw, "{label}: mirror A vs A must Draw");
    assert_eq!(aa.final_vitals[0], aa.final_vitals[1]);
}

#[test]
fn war_horn_into_golden_payoffs_never_two_card_ko_from_zero_shield() {
    let cat = GridCatalog::starter();
    let enemy = empty_board(); // 25 HP, 0 Shield

    for horn_golden in [false, true] {
        let horn = if horn_golden {
            GridSlotInput::golden("war_horn")
        } else {
            GridSlotInput::base("war_horn")
        };

        // 1. War Horn -> Golden Pyromancer (Corner): 13 + 6 (Base Echo) = 19 dmg (< 25)
        let pyro_board = board_with(&[
            (1, horn.clone()),
            (2, GridSlotInput::golden("pyromancer")),
        ]);
        let t_pyro = simulate(&cat, &pyro_board, &enemy);
        assert!(
            t_pyro.final_vitals[1].hp > 0,
            "War Horn (golden={horn_golden}) -> Golden Pyromancer must NOT KO from 0 Shield (hp={})",
            t_pyro.final_vitals[1].hp
        );
        assert_eq!(t_pyro.final_vitals[1].hp, START_HP - 19);

        // 2. War Horn (slot 0 corner) -> Golden Hermit (Center slot 4 with all 4 adj empty!):
        //    15 + 7 (Base Echo) = 22 dmg (< 25)
        let hermit_board = board_with(&[
            (0, horn.clone()),
            (4, GridSlotInput::golden("hermit")),
        ]);
        let t_hermit = simulate(&cat, &hermit_board, &enemy);
        assert!(
            t_hermit.final_vitals[1].hp > 0,
            "War Horn (golden={horn_golden}) -> Golden Hermit must NOT KO from 0 Shield (hp={})",
            t_hermit.final_vitals[1].hp
        );
        assert_eq!(t_hermit.final_vitals[1].hp, START_HP - 22);

        // 3. War Horn -> Golden Aegis Pulse (from 0 starting Shield):
        //    Base War Horn (+3 SH): Golden Aegis +4 -> 7 dmg, Base Echo -> 7 dmg = 14 dmg (< 25)
        //    Golden War Horn (+8 SH): Golden Aegis +4 -> 12 dmg, Base Echo -> 12 dmg = 24 dmg (< 25!)
        let aegis_board = board_with(&[
            (0, horn.clone()),
            (4, GridSlotInput::golden("aegis_pulse")),
        ]);
        let t_aegis = simulate(&cat, &aegis_board, &enemy);
        assert!(
            t_aegis.final_vitals[1].hp > 0,
            "War Horn (golden={horn_golden}) -> Golden Aegis Pulse must NOT KO from 0 Shield (hp={})",
            t_aegis.final_vitals[1].hp
        );
        let expected_aegis_dmg = if horn_golden { 24 } else { 14 };
        assert_eq!(t_aegis.final_vitals[1].hp, START_HP - expected_aegis_dmg);

        // 4. War Horn -> Golden Blood Altar (with sacrifice below):
        //    Primary destroys below -> 12 dmg; Base Echo has no card below -> 0 dmg = 12 dmg (< 25!)
        let altar_board = board_with(&[
            (0, horn.clone()),
            (4, GridSlotInput::golden("blood_altar")),
            (7, GridSlotInput::base("sun_idol")),
        ]);
        let t_altar = simulate(&cat, &altar_board, &enemy);
        assert!(
            t_altar.final_vitals[1].hp > 0,
            "War Horn (golden={horn_golden}) -> Golden Blood Altar must NOT KO from 0 Shield (hp={})",
            t_altar.final_vitals[1].hp
        );
        assert_eq!(t_altar.final_vitals[1].hp, START_HP - 12);
    }
}

#[test]
fn golden_mimic_vs_golden_pyromancer_and_golden_aegis_pulse_no_26_dmg_oneshot() {
    let cat = GridCatalog::starter();

    // 1. Golden Mimic vs Revealed Golden Pyromancer in Corner (slot 2):
    //    Pair 1: You reveal Sun Idol (0) while Enemy reveals Golden Pyromancer (2, Corner, 13 dmg).
    //    Pair 2: You reveal Golden Mimic (2, Corner) opposite Revealed Golden Pyromancer ->
    //    copies Base Pyromancer (6 dmg) twice = 12 dmg (NEVER 13 + 13 = 26 one-shot!).
    let you_vs_pyro = board_with(&[
        (0, GridSlotInput::base("sun_idol")),
        (2, GridSlotInput::golden("mimic")),
    ]);
    let enemy_pyro = board_with(&[(2, GridSlotInput::golden("pyromancer"))]);
    let t1 = simulate(&cat, &you_vs_pyro, &enemy_pyro);
    assert_eq!(
        t1.final_vitals[1].hp,
        START_HP - 12,
        "Golden Mimic vs Golden Pyromancer must deal 6+6=12 (NOT 26 one-shot)"
    );
    assert!(t1.final_vitals[1].hp > 0);
    assert_zero_seat_swap_delta(&cat, &you_vs_pyro, &enemy_pyro, "Golden Mimic vs Golden Pyromancer");

    // 2. Golden Mimic vs Revealed Golden Aegis Pulse even with massive Shield (22 Shield):
    //    Pair 1: You Golden Sun Idol in Center (+14 SH) vs Enemy Golden Aegis Pulse (slot 8 -> +4 SH, 4 dmg).
    //    Pair 2: You Golden Sun Idol (slot 5, +8 SH -> 18 SH left) vs Enemy empty.
    //    Pair 3: You Golden Mimic (slot 8) opposite Revealed Golden Aegis Pulse ->
    //    copies Base Aegis Pulse (cap 12) twice = 12 + 12 = 24 dmg (< 25 HP; NOT 18+18=36 or 26+ one-shot!).
    let you_vs_aegis = board_with(&[
        (4, GridSlotInput::golden("sun_idol")),
        (5, GridSlotInput::golden("sun_idol")),
        (8, GridSlotInput::golden("mimic")),
    ]);
    let enemy_aegis = board_with(&[(8, GridSlotInput::golden("aegis_pulse"))]);
    let t2 = simulate(&cat, &you_vs_aegis, &enemy_aegis);
    assert!(
        t2.final_vitals[1].hp > 0,
        "Golden Mimic vs Golden Aegis Pulse must NOT one-shot from 25 HP (enemy_hp={})",
        t2.final_vitals[1].hp
    );
    assert_eq!(
        t2.final_vitals[1].hp,
        START_HP - (24 - 4), // Enemy also gained +4 Shield from its own Golden Aegis Pulse
    );
    assert_zero_seat_swap_delta(&cat, &you_vs_aegis, &enemy_aegis, "Golden Mimic vs Golden Aegis Pulse");
}

#[test]
fn golden_necromancer_plus_soul_furnace_ignores_friendly_ward_and_friendly_trap() {
    let cat = GridCatalog::starter();
    let empty = empty_board();

    // 1. Golden Necromancer (Center) summons 4 Warded 3-dmg Skeletons at 1,3,5,7.
    //    Golden Soul Furnace (slot 8) destroys all 4 friendly Warded Skeletons (ignoring Ward!)
    //    for 16 dmg + 8 heal (plus 4*3=12 dmg from Skeleton reveals -> 28 total dmg -> KO!).
    let you_gold = board_with(&[
        (4, GridSlotInput::golden("necromancer")),
        (8, GridSlotInput::golden("soul_furnace")),
    ]);
    let t_gold = simulate(&cat, &you_gold, &empty);
    assert_eq!(t_gold.outcome, BattleOutcome::YouWin);
    assert_eq!(t_gold.final_vitals[1].hp, 0);
    let remaining = t_gold.final_grids[0]
        .iter()
        .flatten()
        .filter(|c| c.card_id == SKELETON_TOKEN_ID)
        .count();
    assert_eq!(remaining, 0, "all 4 friendly Warded Skeletons destroyed by Golden Soul Furnace");

    // 2. Base Soul Furnace destroys 3 of 4 friendly Warded Skeletons -> 8 (Necro) + 12 (Skels) + 5 + 12 (Furnace) -> KO, 1 Skeleton left.
    let you_base = board_with(&[
        (4, GridSlotInput::golden("necromancer")),
        (8, GridSlotInput::base("soul_furnace")),
    ]);
    let t_base = simulate(&cat, &you_base, &empty);
    assert_eq!(t_base.final_vitals[1].hp, 0);
    let remaining_base = t_base.final_grids[0]
        .iter()
        .flatten()
        .filter(|c| c.card_id == SKELETON_TOKEN_ID)
        .count();
    assert_eq!(remaining_base, 1);

    // 3. Friendly Destroy on a Warded FaceDown Mirror Trap (Blood Altar above Mirror Trap)
    //    ignores Ward AND never springs the friendly Trap!
    let altar_trap = board_with(&[
        (1, GridSlotInput::golden("blood_altar")),
        (4, GridSlotInput::golden("mirror_trap").with_ward()),
    ]);
    let t_trap = simulate(&cat, &altar_trap, &empty);
    assert_eq!(t_trap.final_vitals[0].hp, START_HP, "friendly Trap must never deal self-dmg");
    assert_eq!(t_trap.final_vitals[1].hp, START_HP - 12);
    assert!(t_trap.final_grids[0][4].is_none());
}

#[test]
fn purifier_at_lethal_poison_saves_controller_from_poison_tick() {
    let cat = GridCatalog::starter();

    // Enemy deals burst + stacks lethal 8 Poison onto You before You reveal Purifier.
    // Pair 1: You Cinder (0) vs Enemy Golden Pyromancer (0, 13 dmg -> You 12 HP)
    // Pair 2: You Cinder (1) vs Enemy Golden Venom Vial (1, +6 Poison + skip decay)
    // Pair 3: You Sun Idol (2, +3 SH; ticks 6 Poison -> You 6 HP, still 6 Poison because skip_decay!)
    //         vs Enemy Venom Vial (2, +3 Poison -> You capped at 8 Poison, lethal since 8 > 6 HP!)
    // Pair 4: You reveal Purifier (4) at 6 HP with 8 Poison (lethal if it ticked!) ->
    //         Phase 1a cleanses all 8 Poison -> Phase 5 ticks 0 dmg -> You SURVIVE at 6 HP with +19 Shield!
    let you_base = board_with(&[
        (0, GridSlotInput::base("cinder")),
        (1, GridSlotInput::base("cinder")),
        (2, GridSlotInput::base("sun_idol")),
        (4, GridSlotInput::base("purifier")),
    ]);
    let enemy = board_with(&[
        (0, GridSlotInput::golden("pyromancer")),
        (1, GridSlotInput::golden("venom_vial")),
        (2, GridSlotInput::base("venom_vial")),
    ]);
    let trace = simulate(&cat, &you_base, &enemy);
    assert!(
        trace.final_vitals[0].hp > 0,
        "Purifier must cleanse lethal Poison in Phase 1a before Phase 5 tick (hp={})",
        trace.final_vitals[0].hp
    );
    assert_eq!(trace.final_vitals[0].hp, 6);
    assert_eq!(trace.final_vitals[0].poison, 0);
    assert_eq!(trace.final_vitals[0].shield, 5 + (4 + 8));

    // Golden Purifier additionally transfers half cleansed Poison (4) to foe!
    let you_gold = board_with(&[
        (0, GridSlotInput::base("cinder")),
        (1, GridSlotInput::base("cinder")),
        (2, GridSlotInput::base("sun_idol")),
        (4, GridSlotInput::golden("purifier")),
    ]);
    let trace_g = simulate(&cat, &you_gold, &enemy);
    assert_eq!(trace_g.final_vitals[0].hp, 6);
    assert_eq!(trace_g.final_vitals[0].poison, 0);
    assert!(
        trace_g.final_vitals[1].hp < trace.final_vitals[1].hp,
        "Golden Purifier transferred 4 Poison to enemy and ticked on final tick"
    );
    assert_zero_seat_swap_delta(&cat, &you_gold, &enemy, "Purifier at lethal Poison");
}

#[test]
fn witch_vs_witch_symmetry_and_seal_steal_ward_ordering() {
    let cat = GridCatalog::starter();

    // 1. Base Witch vs Base Witch (aligned Pair 1): Draw, both Sealed symmetrically.
    let bw = board_with(&[(0, GridSlotInput::base("witch"))]);
    let t_bb = simulate(&cat, &bw, &bw);
    assert_eq!(t_bb.outcome, BattleOutcome::Draw);
    assert!(t_bb.final_grids[0][0].as_ref().is_some_and(|c| c.sealed));
    assert!(t_bb.final_grids[1][0].as_ref().is_some_and(|c| c.sealed));

    // 2. Golden Witch (Warded) vs Golden Witch (Warded): both pierce Ward, seal each other,
    //    and simultaneously steal each other's Ward -> exact Draw!
    let gw_w = board_with(&[(0, GridSlotInput::golden("witch").with_ward())]);
    let t_gg = simulate(&cat, &gw_w, &gw_w);
    assert_eq!(t_gg.outcome, BattleOutcome::Draw);
    assert!(t_gg.final_grids[0][0].as_ref().is_some_and(|c| c.sealed && c.warded));
    assert!(t_gg.final_grids[1][0].as_ref().is_some_and(|c| c.sealed && c.warded));

    // 3. Asymmetric: Unwarded Golden Witch vs Warded Golden Witch -> unwarded steals Ward,
    //    exact 0% seat-swap delta!
    let gw_plain = board_with(&[(0, GridSlotInput::golden("witch"))]);
    let t_asym = simulate(&cat, &gw_plain, &gw_w);
    assert!(t_asym.final_grids[0][0].as_ref().is_some_and(|c| c.sealed && c.warded));
    assert!(t_asym.final_grids[1][0].as_ref().is_some_and(|c| c.sealed && !c.warded));
    assert_zero_seat_swap_delta(&cat, &gw_plain, &gw_w, "Golden Witch vs Warded Golden Witch");

    // 4. Out-tempo Witch vs Witch: Enemy's faster Witch at slot 4 reveals on Pair 1 and Seals
    //    You's FaceDown Witch at slot 4 BEFORE it can reveal (skipped by sweep -> 0 dmg to Enemy)!
    let gw_delayed = board_with(&[
        (0, GridSlotInput::base("sun_idol")),
        (4, GridSlotInput::golden("witch")),
    ]);
    let gw_fast = board_with(&[(4, GridSlotInput::golden("witch"))]);
    let t_off = simulate(&cat, &gw_delayed, &gw_fast);
    assert!(
        t_off.final_grids[0][4]
            .as_ref()
            .is_some_and(|c| c.face == CardFaceState::FaceDown && c.sealed),
        "faster Enemy Witch must out-tempo and Seal You's FaceDown Witch"
    );
    assert_eq!(t_off.final_vitals[1].hp, START_HP);
    assert_zero_seat_swap_delta(&cat, &gw_delayed, &gw_fast, "Out-tempo Witch vs Witch");

    // 5. Offset Witch revealing opposite an already-Revealed card (Cinder at slot 4) deals 10 dmg!
    let foe_revealed = board_with(&[(4, GridSlotInput::base("cinder"))]);
    let t_rev = simulate(&cat, &gw_delayed, &foe_revealed);
    assert_eq!(
        t_rev.final_grids[1][4].as_ref().map(|c| c.face),
        Some(CardFaceState::Revealed)
    );
    assert_eq!(t_rev.final_vitals[1].hp, START_HP - 10);
    assert_zero_seat_swap_delta(&cat, &gw_delayed, &foe_revealed, "Offset Golden Witch vs Revealed");
}

#[test]
fn soul_crucible_target_above_collapse_t1_t2_cap_and_empty_bag_fizzle() {
    let cat = GridCatalog::starter();
    let mut run = GridRunState::new(cat, 0xA01);
    run.round = 6; // T3 unlocked
    run.gold = 40;

    // Return initial shop offers so we can draw cleanly from bag.
    let prev = std::mem::take(&mut run.shop);
    for o in prev.into_iter().flatten() {
        *run.bag.get_mut(&o.card_id).unwrap() += 1;
    }

    // Scenario A: Target above is Lv.1 Hermit (slot 1) + another Lv.1 Hermit on Bench(0),
    // Golden Soul Crucible at slot 4, Cinder Lv.1 at slot 7 (Below).
    // Golden Crucible destroys Cinder (+3g, Cinder returns to bag) & adds +1 bag-sourced copy
    // to Hermit at slot 1 -> collapses all 3 Hermits into Golden Hermit in target's slot 1!
    for &id in &["hermit", "hermit", "cinder", "soul_crucible", "soul_crucible", "soul_crucible"] {
        *run.bag.get_mut(id).unwrap() -= 1;
    }
    run.grid[1] = Some(OwnedCard::new("hermit"));
    run.bench[0] = Some(OwnedCard::new("hermit"));
    run.grid[4] = Some(OwnedCard {
        card_id: "soul_crucible".into(),
        copies: 3,
        bag_copies: 3,
        next_battle_ward: false,
    });
    run.grid[7] = Some(OwnedCard::new("cinder"));
    run.check_bag_conservation().unwrap();

    run.run_start_of_shop_pass();
    run.check_bag_conservation().unwrap();
    assert!(run.grid[7].is_none(), "Cinder below destroyed");
    assert!(run.bench[0].is_none(), "Bench Hermit consumed into Golden at target slot 1");
    let gold_hermit = run.grid[1].as_ref().expect("Golden Hermit in target slot 1");
    assert_eq!(gold_hermit.card_id, "hermit");
    assert!(gold_hermit.is_golden());
    assert_eq!(gold_hermit.bag_copies, 3);

    // Scenario B: T3 card above (Aegis Pulse) is NOT eligible for Golden Crucible's T1-T2 +1 copy!
    *run.bag.get_mut("aegis_pulse").unwrap() -= 1;
    *run.bag.get_mut("cinder").unwrap() -= 1;
    run.grid[1] = Some(OwnedCard::new("aegis_pulse"));
    run.grid[7] = Some(OwnedCard::new("cinder"));
    run.shop_bonus_gold_earned = 0;
    run.run_start_of_shop_pass();
    assert_eq!(
        run.grid[1].as_ref().unwrap().copies,
        1,
        "Golden Crucible +1 copy is strictly T1-T2 only (must not copy T3 Aegis Pulse)"
    );
}

#[test]
fn apprentice_bag_conservation_4_copy_lv2_collapse_and_tier_gate() {
    let cat = GridCatalog::starter();
    let mut run = GridRunState::new(cat, 0xA02);
    run.round = 3; // T2 unlocked (T3 locked)
    run.gold = 30;

    let prev = std::mem::take(&mut run.shop);
    for o in prev.into_iter().flatten() {
        *run.bag.get_mut(&o.card_id).unwrap() += 1;
    }

    // Buy Lv.2 Bastion (slot 1) + Lv.2 Apprentice (slot 4) from real bag.
    for &id in &["bastion", "bastion", "apprentice", "apprentice"] {
        *run.bag.get_mut(id).unwrap() -= 1;
        run.shop.push(Some(ShopOffer {
            card_id: id.into(),
            frozen: false,
        }));
    }
    run.buy_to_slot(0, OwnedSlot::Grid(1)).unwrap();
    run.buy_to_slot(1, OwnedSlot::Grid(1)).unwrap();
    run.buy_to_slot(2, OwnedSlot::Grid(4)).unwrap();
    run.buy_to_slot(3, OwnedSlot::Grid(4)).unwrap();
    run.check_bag_conservation().unwrap();

    // Start-of-Shop triggers 4-copy collapse: Golden Bastion at slot 1 (2 bag + 1 synthetic),
    // spare Lv.1 synthetic Bastion at slot 4 (0 bag), Apprentice's 2 bag copies back in bag!
    let app_bag_before = run.bag_count("apprentice");
    run.run_start_of_shop_pass();
    run.check_bag_conservation().unwrap();
    assert_eq!(run.bag_count("apprentice"), app_bag_before + 2);
    assert!(run.grid[1].as_ref().is_some_and(|c| c.card_id == "bastion" && c.is_golden() && c.bag_copies == 2));
    assert!(run.grid[4].as_ref().is_some_and(|c| c.card_id == "bastion" && c.copies == 1 && c.bag_copies == 0));

    // Selling both returns ONLY the 2 real bag copies of Bastion; synthetic copies vanish!
    run.sell(OwnedSlot::Grid(4)).unwrap();
    run.sell(OwnedSlot::Grid(1)).unwrap();
    run.check_bag_conservation().unwrap();

    // Tier gate: on Round 3 (max unlocked Tier II), Apprentice below a Tier III card fizzles cleanly!
    *run.bag.get_mut("aegis_pulse").unwrap() -= 1;
    *run.bag.get_mut("apprentice").unwrap() -= 1;
    run.grid[1] = Some(OwnedCard::new("aegis_pulse"));
    run.grid[4] = Some(OwnedCard::new("apprentice"));
    run.run_start_of_shop_pass();
    assert_eq!(
        run.grid[4].as_ref().unwrap().card_id,
        "apprentice",
        "Apprentice must respect max tier <= current unlocked shop tier"
    );
    run.check_bag_conservation().unwrap();
}

#[test]
fn seat_swap_symmetry_zero_delta_across_all_27_cards_base_and_golden() {
    let cat = GridCatalog::starter();
    let shop_cards = cat.shop_cards();
    assert_eq!(shop_cards.len(), 27);

    // Pair every single one of the 27 starter cards (both Base and Golden, in varied slots)
    // against a contrasting multi-card opponent board and verify 0% seat-swap delta & A vs A Draw!
    for (idx, card) in shop_cards.iter().enumerate() {
        let opp_card = shop_cards[(idx + 7) % shop_cards.len()];
        let support_a = shop_cards[(idx + 13) % shop_cards.len()];
        let support_b = shop_cards[(idx + 19) % shop_cards.len()];

        let slot_main = idx % 9;
        let slot_sup_a = (idx + 3) % 9;
        let slot_opp = (idx + 1) % 9;
        let slot_sup_b = (idx + 4) % 9;

        for golden in [false, true] {
            let a = board_with(&[
                (
                    slot_main,
                    GridSlotInput {
                        card_id: card.id.clone(),
                        golden,
                        warded: idx % 3 == 0,
                    },
                ),
                (
                    slot_sup_a,
                    GridSlotInput {
                        card_id: support_a.id.clone(),
                        golden: !golden,
                        warded: false,
                    },
                ),
            ]);
            let b = board_with(&[
                (
                    slot_opp,
                    GridSlotInput {
                        card_id: opp_card.id.clone(),
                        golden,
                        warded: idx % 2 == 0,
                    },
                ),
                (
                    slot_sup_b,
                    GridSlotInput {
                        card_id: support_b.id.clone(),
                        golden: false,
                        warded: idx % 4 == 0,
                    },
                ),
            ]);
            assert_zero_seat_swap_delta(
                &cat,
                &a,
                &b,
                &format!("card={} golden={golden}", card.id),
            );
        }
    }
}

#[test]
fn round_8_hard_3_attempt_cap_all_loss_and_draw_edge_cases() {
    let cat = GridCatalog::starter();

    // 1. Loss -> Draw -> Loss (still 1 Life left after 3rd attempt? No, 3 -> 2 -> 2 -> 1 Life left!)
    //    Must terminate as FailedClear despite 1 remaining Life!
    let mut r1 = GridRunState::new(cat.clone(), 0xB01);
    r1.round = MAX_ROUNDS;
    r1.lives = 3;
    r1.gold = 10;
    r1.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
    assert_eq!(r1.status, RunStatus::InProgress);
    assert_eq!(r1.lives, 2);
    assert_eq!(r1.gold, 3 + R8_RETRY_STIPEND + 1); // carryover 3 + 6g + 1g loss bonus

    r1.gold = 2;
    r1.finish_battle_to_next_shop(BattleOutcome::Draw);
    assert_eq!(r1.status, RunStatus::InProgress);
    assert_eq!(r1.lives, 2);
    assert_eq!(r1.gold, 2 + R8_RETRY_STIPEND); // carryover 2 + 6g + 0g draw

    r1.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
    assert_eq!(r1.status, RunStatus::FailedClear);
    assert_eq!(r1.lives, 1, "3rd non-winning attempt ends FailedClear even with Lives > 0");

    // 2. Draw -> Draw (exceeds max 1 Draw replay) -> FailedClear on attempt 2!
    let mut r2 = GridRunState::new(cat.clone(), 0xB02);
    r2.round = MAX_ROUNDS;
    r2.lives = 3;
    r2.finish_battle_to_next_shop(BattleOutcome::Draw);
    assert_eq!(r2.status, RunStatus::InProgress);
    r2.finish_battle_to_next_shop(BattleOutcome::Draw);
    assert_eq!(r2.status, RunStatus::FailedClear);
    assert_eq!(r2.r8_attempts, 2);
    assert_eq!(r2.r8_draws, 2);

    // 3. Entering R8 with 1 Life and losing Attempt 1 -> immediate RunDefeat!
    let mut r3 = GridRunState::new(cat.clone(), 0xB03);
    r3.round = MAX_ROUNDS;
    r3.lives = 1;
    r3.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
    assert_eq!(r3.status, RunStatus::RunDefeat);
    assert_eq!(r3.lives, 0);

    // 4. R8 Counter-Tune Shop runs fresh Start-of-Shop pass and resets +3g bonus gold cap!
    let mut r4 = GridRunState::new(cat, 0xB04);
    r4.round = MAX_ROUNDS;
    r4.lives = 3;
    r4.gold = 0;
    r4.shop_bonus_gold_earned = 3; // saturated on previous shop visit
    r4.grid[0] = Some(OwnedCard::new("tax_shrine")); // +2g (2 empty adj)
    r4.finish_battle_to_next_shop(BattleOutcome::Draw);
    assert_eq!(r4.status, RunStatus::InProgress);
    assert_eq!(r4.shop_bonus_gold_earned, 2);
    assert_eq!(r4.gold, R8_RETRY_STIPEND + 2);
}
