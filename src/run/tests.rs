//! Comprehensive Pure Mode Run Engine unit tests (games#29).

use std::collections::HashSet;

use super::*;
use crate::battle::{AuraHook, AuraSpec, Effect, LanePlace, Target, TeamPlace, Trigger, UnitSpec};

fn test_catalog() -> CardCatalog {
    let cards = vec![
        // Tier 1 (4 base cards)
        CatalogCard::base(
            "knight",
            "Knight",
            1,
            UnitSpec::new("Knight", 1, 2).with(
                Trigger::StartOfBattle,
                Effect::AddLaneAura {
                    aura: AuraSpec::new("Shield", Some(2), vec![AuraHook::Absorb]),
                    place: LanePlace::Mine,
                },
            ),
        ),
        CatalogCard::base(
            "archer",
            "Archer",
            1,
            UnitSpec::new("Archer", 2, 2).with(
                Trigger::StartOfBattle,
                Effect::Damage {
                    to: Target::Opposite,
                    amount: 1,
                },
            ),
        ),
        CatalogCard::base(
            "dual_wielder",
            "Dual Wielder",
            1,
            UnitSpec::new("Dual Wielder", 2, 2).strikes(2),
        ),
        CatalogCard::base(
            "egg",
            "Dragon Egg",
            1,
            UnitSpec::new("Dragon Egg", 0, 2).with(
                Trigger::OnDeath,
                Effect::Summon {
                    unit: Box::new(UnitSpec::new("Dragon", 3, 2)),
                    inherit: crate::battle::Inherit::No,
                    at: crate::battle::SummonAt::MyLane,
                },
            ),
        ),
        // Tier 2 (4 base cards)
        CatalogCard::base(
            "captain",
            "Captain",
            2,
            UnitSpec::new("Captain", 2, 4).with(
                Trigger::StartOfBattle,
                Effect::AddTeamAura {
                    aura: AuraSpec::new("Armor", None, vec![AuraHook::Reduce { by: 1, min: 1 }])
                        .while_alive(),
                    place: TeamPlace::Mine,
                },
            ),
        ),
        CatalogCard::base("beastmaster", "Beastmaster", 2, UnitSpec::new("Beastmaster", 2, 3)),
        CatalogCard::base("necromancer", "Necromancer", 2, UnitSpec::new("Necromancer", 2, 3)),
        CatalogCard::base("mimic", "Mimic", 2, UnitSpec::new("Mimic", 2, 3)),
        // Tier 3 (3 base cards)
        CatalogCard::base(
            "sentinel",
            "Sentinel",
            3,
            UnitSpec::new("Sentinel", 3, 5).with(
                Trigger::StartOfRound,
                Effect::HealPlayer {
                    to: TeamPlace::Mine,
                    amount: 1,
                },
            ),
        ),
        CatalogCard::base(
            "pyromancer",
            "Pyromancer",
            3,
            UnitSpec::new("Pyromancer", 4, 3).with(
                Trigger::StartOfRound,
                Effect::DamagePlayer {
                    to: TeamPlace::Theirs,
                    amount: 2,
                },
            ),
        ),
        CatalogCard::base("warden", "Warden", 3, UnitSpec::new("Warden", 3, 6)),
        // Tier 4 (3 base cards)
        CatalogCard::base("colossus", "Colossus", 4, UnitSpec::new("Colossus", 6, 8)),
        CatalogCard::base("oracle", "Oracle", 4, UnitSpec::new("Oracle", 4, 7)),
        CatalogCard::base("harbinger", "Harbinger", 4, UnitSpec::new("Harbinger", 7, 5)),
        // Curated Dual-Color Fusions (Fusion-only, never sold raw in shop)
        CatalogCard::fusion(
            "vanguard_bow",
            "Vanguard Bow",
            2, // T1 × T1 -> T2
            UnitSpec::new("Vanguard Bow", 3, 4),
        ),
        CatalogCard::fusion(
            "pack_leader",
            "Pack Leader",
            3, // T2 × T1 -> T3
            UnitSpec::new("Pack Leader", 3, 4),
        ),
        CatalogCard::fusion(
            "lich",
            "Lich",
            3, // T2 × T2 -> T3
            UnitSpec::new("Lich", 4, 5),
        ),
        CatalogCard::fusion(
            "solar_tyrant",
            "Solar Tyrant",
            4, // T3 × T3 -> T4
            UnitSpec::new("Solar Tyrant", 6, 7),
        ),
    ];

    let fusions = vec![
        FusionRecipe::new("knight", "archer", "vanguard_bow"),
        FusionRecipe::new("beastmaster", "dual_wielder", "pack_leader"),
        FusionRecipe::new("mimic", "necromancer", "lich"),
        FusionRecipe::new("sentinel", "pyromancer", "solar_tyrant"),
    ];

    let catalog = CardCatalog::new(cards, fusions);
    catalog.validate().expect("test catalog must be valid");
    catalog
}

fn empty_team() -> StackedTeam {
    Default::default()
}

fn single_unit_team(lane: usize, pwr: i32, hp: i32) -> StackedTeam {
    let mut team: StackedTeam = Default::default();
    team[lane].push(UnitSpec::new("Dummy", pwr, hp));
    team
}

#[test]
fn curves_match_settled_pure_mode_spec() {
    let expected_gold = [4, 5, 6, 7, 8, 9, 10, 10, 10, 10, 10, 10];
    let expected_budget = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 12];
    let expected_tier = [1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 4];

    for r in 1..=MAX_ROUNDS {
        let i = (r - 1) as usize;
        assert_eq!(round_gold(r), expected_gold[i], "gold on R{r}");
        assert_eq!(tier_budget(r), expected_budget[i], "budget on R{r}");
        assert_eq!(unlocked_shop_tier(r), expected_tier[i], "shop tier on R{r}");
    }

    assert_eq!(next_shop_tier_unlock(1), Some((2, 3)));
    assert_eq!(next_shop_tier_unlock(3), Some((3, 6)));
    assert_eq!(next_shop_tier_unlock(6), Some((4, 9)));
    assert_eq!(next_shop_tier_unlock(9), None);

    assert_eq!(fusion_tier(1, 1), 2);
    assert_eq!(fusion_tier(1, 2), 3);
    assert_eq!(fusion_tier(2, 1), 3);
    assert_eq!(fusion_tier(2, 2), 3);
    assert_eq!(fusion_tier(2, 3), 4);
    assert_eq!(fusion_tier(3, 3), 4);
}

#[test]
fn shop_excludes_fusions_and_caps_at_pool_max_tier() {
    let cat = test_catalog();
    assert_eq!(cat.max_shop_tier(), 4);

    // Check automatic Shop Tier unlock progression across R1..=R12 and zero fusion leaks.
    let mut run = RunState::new(cat.clone(), 101);
    let mut seen_tiers = HashSet::new();
    for round in 1..=MAX_ROUNDS {
        assert_eq!(run.round(), round);
        assert_eq!(run.effective_shop_tier(), unlocked_shop_tier(round));
        for _ in 0..15 {
            for slot in run.shop() {
                let def = cat.card(&slot.card_id).unwrap();
                assert!(!def.is_fusion, "fusion '{}' leaked into shop!", def.id);
                assert!(
                    def.tier <= run.effective_shop_tier(),
                    "tier {} rolled on R{} (cap {})",
                    def.tier,
                    round,
                    run.effective_shop_tier()
                );
                seen_tiers.insert(def.tier);
            }
            if run.gold() >= REROLL_COST {
                run.reroll().unwrap();
            }
        }
        if round < MAX_ROUNDS {
            // Win quickly with a dummy board? Even empty vs empty is Draw (0 lives lost).
            run.fight_round(&empty_team()).unwrap();
            run.advance_round().unwrap();
        }
    }
    assert!(seen_tiers.contains(&1));
    assert!(seen_tiers.contains(&2));
    assert!(seen_tiers.contains(&3));
    assert!(seen_tiers.contains(&4));

    // Pool capped at Tier 2 must cap R6 and R9 effective shop tier at 2.
    let small_cards: Vec<CatalogCard> = cat
        .cards
        .iter()
        .filter(|c| !c.is_fusion && c.tier <= 2)
        .cloned()
        .collect();
    let small_cat = CardCatalog::new(small_cards, vec![]);
    assert_eq!(small_cat.max_shop_tier(), 2);
    assert_eq!(small_cat.effective_shop_tier(1), 1);
    assert_eq!(small_cat.effective_shop_tier(3), 2);
    assert_eq!(small_cat.effective_shop_tier(6), 2);
    assert_eq!(small_cat.effective_shop_tier(9), 2);
}

#[test]
fn buy_sell_reroll_and_freeze_semantics() {
    let mut run = RunState::new(test_catalog(), 7);
    assert_eq!(run.gold(), 4);
    assert_eq!(run.shop().len(), SHOP_SLOTS);

    // Buy slot 0 (3g) -> 1g left.
    let bought = run.buy(0).unwrap();
    assert_eq!(run.gold(), 1);
    assert!(run.shop()[0].sold);
    assert_eq!(run.hand().len(), 1);

    // Buying same slot again fails with SlotAlreadySold.
    assert_eq!(run.buy(0), Err(RunError::SlotAlreadySold(0)));
    // Buying slot 1 with 1g fails with InsufficientGold.
    assert_eq!(
        run.buy(1),
        Err(RunError::InsufficientGold { have: 1, need: 3 })
    );
    // Invalid slot fails.
    assert_eq!(run.buy(99), Err(RunError::InvalidSlot(99)));

    // Freeze slot 1 & slot 2 individually (free!).
    assert!(run.toggle_freeze_slot(1).unwrap());
    assert!(run.toggle_freeze_slot(2).unwrap());
    assert_eq!(run.gold(), 1);
    assert!(run.is_shop_frozen());
    let keep_1 = run.shop()[1].card_id.clone();
    let keep_2 = run.shop()[2].card_id.clone();

    // Advance round: frozen unsold slots 1 and 2 are preserved (and unfrozen), sold slot 0 refills.
    run.fight_round(&empty_team()).unwrap();
    assert_eq!(run.advance_round().unwrap(), 2);
    assert_eq!(run.gold(), 5);
    assert!(!run.is_shop_frozen());
    assert!(!run.shop()[0].sold);
    assert_eq!(run.shop()[1].card_id, keep_1);
    assert_eq!(run.shop()[2].card_id, keep_2);

    // Whole-shop freeze toggle freezes all unsold slots, then unfreezes all.
    assert!(run.toggle_freeze_shop().unwrap());
    assert!(run.shop().iter().all(|s| s.frozen));
    assert!(!run.toggle_freeze_shop().unwrap());
    assert!(run.shop().iter().all(|s| !s.frozen));

    // Reroll costs 1g and clears any freeze.
    run.toggle_freeze_shop().unwrap();
    run.reroll().unwrap();
    assert_eq!(run.gold(), 4);
    assert!(!run.is_shop_frozen());

    // Sell from Hand (+1g) and from Board (+1g).
    let id_on_board = bought.instance_id;
    run.place_from_hand(id_on_board, 0, StackInsert::Top).unwrap();
    let new_gold = run.sell(id_on_board).unwrap();
    assert_eq!(new_gold, 5);
    assert!(run.lane(0).unwrap().is_empty());

    let bought2 = run.buy(0).unwrap();
    assert_eq!(run.gold(), 2);
    assert_eq!(run.sell(bought2.instance_id).unwrap(), 3);
    assert!(run.hand().is_empty());
}

#[test]
fn hand_10_card_limit_and_unlimited_above_below_board_stacking() {
    let mut run = RunState::new(test_catalog(), 55);

    // Advance to Round 11 for 12★ Tier Budget so we can build a deep 6-card stack.
    for _ in 1..11 {
        run.fight_round(&empty_team()).unwrap();
        run.advance_round().unwrap();
    }
    assert_eq!(run.tier_budget(), 12);

    // Fill Hand to 10 cards (mix so none reaches 3 non-awoken copies).
    let ids_to_grant = [
        "knight", "knight", "archer", "archer", "dual_wielder", "dual_wielder", "egg", "egg",
        "captain", "captain",
    ];
    let mut ids = Vec::new();
    for card_id in ids_to_grant {
        let out = run.grant_card(card_id, false).unwrap();
        assert!(out.awakened.is_none());
        ids.push(out.instance_id);
    }
    assert_eq!(run.hand().len(), MAX_HAND);

    // 11th distinct card fails with HandFull.
    assert_eq!(
        run.grant_card("mimic", false),
        Err(RunError::HandFull { max: MAX_HAND })
    );

    // Stack 6 Tier-1 cards into Lane 0 (no stack depth cap!) using Top, Bottom, Above, Below.
    let k1 = ids[0];
    let k2 = ids[1];
    let a1 = ids[2];
    let a2 = ids[3];
    let d1 = ids[4];
    let d2 = ids[5];

    run.place_from_hand(k1, 0, StackInsert::Top).unwrap(); // [k1]
    run.place_from_hand(a1, 0, StackInsert::Bottom).unwrap(); // [a1, k1]
    run.place_from_hand(d1, 0, StackInsert::Above(0)).unwrap(); // [a1, d1, k1]
    run.place_from_hand(k2, 0, StackInsert::Below(2)).unwrap(); // [a1, d1, k2, k1]
    run.place_from_hand(a2, 0, StackInsert::At(0)).unwrap(); // [a2, a1, d1, k2, k1]
    run.move_relative_to(d2, d1, true).unwrap(); // directly above d1 -> [a2, a1, d1, d2, k2, k1]

    let stack_ids: Vec<InstanceId> = run.lane(0).unwrap().iter().map(|c| c.id).collect();
    assert_eq!(stack_ids, vec![a2, a1, d1, d2, k2, k1]);
    assert_eq!(run.top_of_lane(0).unwrap().id, k1);
    assert_eq!(run.board_budget_used(), 6);

    // Reorder within the same lane: move bottom a2 to Top, and move k1 directly below d1.
    run.move_on_board(a2, 0, StackInsert::Top).unwrap(); // [a1, d1, d2, k2, k1, a2]
    run.move_relative_to(k1, d1, false).unwrap(); // [a1, k1, d1, d2, k2, a2]
    let stack_ids: Vec<InstanceId> = run.lane(0).unwrap().iter().map(|c| c.id).collect();
    assert_eq!(stack_ids, vec![a1, k1, d1, d2, k2, a2]);

    // Move across lanes freely, and return to Hand freely.
    run.move_on_board(a2, 4, StackInsert::Top).unwrap();
    assert_eq!(run.lane(4).unwrap().len(), 1);
    assert_eq!(run.lane(0).unwrap().len(), 5);
    run.return_to_hand(a2).unwrap();
    assert!(run.lane(4).unwrap().is_empty());
    assert_eq!(run.board_budget_used(), 5);
}

#[test]
fn tier_budget_enforced_and_awoken_keeps_base_tier_cost() {
    let mut run = RunState::new(test_catalog(), 13);
    assert_eq!(run.tier_budget(), 2); // Round 1 = 2★

    let c1 = run.grant_card("knight", false).unwrap().instance_id; // 1★
    let c2 = run.grant_card("archer", false).unwrap().instance_id; // 1★
    let c3 = run.grant_card("dual_wielder", false).unwrap().instance_id; // 1★
    let t3 = run.grant_card("sentinel", false).unwrap().instance_id; // 3★

    // Placing 3★ card on 2★ budget fails cleanly.
    assert_eq!(
        run.place_from_hand(t3, 0, StackInsert::Top),
        Err(RunError::OverTierBudget {
            used: 0,
            cost: 3,
            limit: 2
        })
    );

    // Place two 1★ cards -> exact 2★ budget.
    run.place_from_hand(c1, 0, StackInsert::Top).unwrap();
    run.place_from_hand(c2, 1, StackInsert::Top).unwrap();
    assert_eq!(run.board_budget_used(), 2);
    assert_eq!(run.remaining_budget(), 0);

    // 3rd 1★ card rejected.
    assert_eq!(
        run.place_from_hand(c3, 2, StackInsert::Top),
        Err(RunError::OverTierBudget {
            used: 2,
            cost: 1,
            limit: 2
        })
    );

    // Moving already-placed cards on board still succeeds at exact 2★ cap!
    run.move_on_board(c2, 0, StackInsert::Above(0)).unwrap();
    assert_eq!(run.lane(0).unwrap().len(), 2);
    assert_eq!(run.board_budget_used(), 2);

    // Awoken Tier I still costs 1★ (NOT 2★).
    run.return_to_hand(c1).unwrap();
    run.return_to_hand(c2).unwrap();
    let aw_knight = run.grant_card("knight", true).unwrap().instance_id;
    let aw_archer = run.grant_card("archer", true).unwrap().instance_id;
    run.place_from_hand(aw_knight, 0, StackInsert::Top).unwrap();
    run.place_from_hand(aw_archer, 1, StackInsert::Top).unwrap();
    assert_eq!(run.board_budget_used(), 2);
}

#[test]
fn awaken_merges_three_copies_across_hand_and_board_and_queues_t_plus_1_discover() {
    let cat = test_catalog();
    let mut run = RunState::new(cat.clone(), 99);

    // Put 1 Knight on Board (lane 2) and 1 Knight in Hand, then acquire 3rd Knight -> Awaken!
    let k1 = run.grant_card("knight", false).unwrap().instance_id;
    run.place_from_hand(k1, 2, StackInsert::Top).unwrap();
    let k2 = run.grant_card("knight", false).unwrap().instance_id;
    let out = run.grant_card("knight", false).unwrap();

    let ev = out.awakened.expect("3rd copy must trigger Awaken");
    assert_eq!(ev.card_id, "knight");
    assert_eq!(ev.consumed_ids[0], k1);
    assert_eq!(ev.consumed_ids[1], k2);
    // Anchored at k1's board position (lane 2, height 0).
    assert_eq!(ev.location, CardLocation::Board { lane: 2, height: 0 });
    assert_eq!(run.lane(2).unwrap().len(), 1);
    assert!(run.lane(2).unwrap()[0].awoken);
    assert_eq!(run.board_budget_used(), 1, "Awoken Tier I still costs 1★");
    assert!(run.hand().is_empty());

    // Doubled combat stats in StackedTeam.
    let team = run.board_to_stacked_team().unwrap();
    let spec = &team[2][0];
    assert_eq!(spec.pwr, 2); // 1 * 2
    assert_eq!(spec.hp, 4); // 2 * 2
    assert!(matches!(
        &spec.abilities[0].effect,
        Effect::AddLaneAura { aura, .. } if aura.charges == Some(4)
    ));

    // Discover prompt: target T+1 = Tier 2, rolled Tier 2, 3 distinct non-fusion Tier 2 cards.
    assert_eq!(ev.discover.target_tier, 2);
    assert_eq!(ev.discover.rolled_tier, 2);
    assert_eq!(ev.discover.choices.len(), 3);
    let unique: HashSet<&String> = ev.discover.choices.iter().collect();
    assert_eq!(unique.len(), 3);
    for id in &ev.discover.choices {
        let def = cat.card(id).unwrap();
        assert!(!def.is_fusion);
        assert_eq!(def.tier, 2);
    }

    // Pick choice 0 from Discover into Hand.
    let picked_id = ev.discover.choices[0].clone();
    let pick_out = run.pick_discover(0).unwrap();
    assert_eq!(run.instance(pick_out.instance_id).unwrap().card_id, picked_id);
    assert!(run.current_discover().is_none());

    // Awakening a Tier 4 card caps Discover at max_shop_tier (4).
    run.grant_card("colossus", false).unwrap();
    run.grant_card("colossus", false).unwrap();
    let t4_aw = run.grant_card("colossus", false).unwrap().awakened.unwrap();
    assert_eq!(t4_aw.discover.target_tier, 5);
    assert_eq!(t4_aw.discover.rolled_tier, 4);
    for id in &t4_aw.discover.choices {
        assert_eq!(cat.card(id).unwrap().tier, 4);
    }
    run.pick_discover(0).unwrap();

    // Full 10/10 Hand STILL allows acquiring the 3rd copy that triggers Awaken!
    let mut run2 = RunState::new(cat, 100);
    run2.grant_card("archer", false).unwrap();
    run2.grant_card("archer", false).unwrap();
    for card_id in [
        "knight",
        "knight",
        "dual_wielder",
        "dual_wielder",
        "egg",
        "egg",
        "captain",
        "captain",
    ] {
        run2.grant_card(card_id, false).unwrap();
    }
    assert_eq!(run2.hand().len(), 10);
    let aw = run2.grant_card("archer", false).unwrap();
    assert!(aw.awakened.is_some());
    assert_eq!(run2.hand().len(), 9, "3 copies in hand merged into 1 Awoken");
}

#[test]
fn awaken_supports_custom_awoken_spec_override() {
    let custom_spec = UnitSpec::new("Custom Knight", 5, 9);
    let cat = CardCatalog::new(
        vec![
            CatalogCard::base("knight", "Knight", 1, UnitSpec::new("Knight", 1, 2))
                .with_awoken_spec(custom_spec.clone()),
        ],
        vec![],
    );
    assert_eq!(cat.unit_spec("knight", true), Some(custom_spec));
}

#[test]
fn curated_fusion_max_plus_one_same_tier_discover_and_budget_safety() {
    let cat = test_catalog();
    let mut run = RunState::new(cat.clone(), 42);

    // 1. T1 × T1 -> T2 (Knight + Archer -> Vanguard Bow), both on Board on R1 (2★ budget).
    let aw_k = run.grant_card("knight", true).unwrap().instance_id;
    let aw_a = run.grant_card("archer", true).unwrap().instance_id;
    run.place_from_hand(aw_k, 0, StackInsert::Top).unwrap();
    run.place_from_hand(aw_a, 1, StackInsert::Top).unwrap();
    assert_eq!(run.board_budget_used(), 2);

    // Order-independent: fuse(archer, knight) matches Knight × Archer.
    let res = run.fuse(aw_a, aw_k).unwrap();
    let FusionOutcome::Fused {
        result_id,
        card_id,
        result_tier,
        location,
        discover,
        ..
    } = res
    else {
        panic!("expected Fused");
    };
    assert_eq!(card_id, "vanguard_bow");
    assert_eq!(result_tier, 2);
    assert_eq!(location, CardLocation::Board { lane: 0, height: 0 });
    assert_eq!(run.board_budget_used(), 2);
    assert!(!run.instance(result_id).unwrap().awoken);

    // Same-tier Discover (F = 2): 3 distinct non-fusion Tier 2 cards.
    assert_eq!(discover.target_tier, 2);
    assert_eq!(discover.rolled_tier, 2);
    assert_eq!(discover.choices.len(), 3);
    for id in &discover.choices {
        let def = cat.card(id).unwrap();
        assert!(!def.is_fusion);
        assert_eq!(def.tier, 2);
    }

    // 2. Budget-safety fallback: R1 (2★ budget), board has Awoken Knight (1★) + Egg (1★) = 2★,
    // Hand has Awoken Archer. Fusing Knight (board) + Archer (hand) makes Vanguard Bow (2★),
    // which + Egg (1★) would be 3★ > 2★, so Vanguard Bow safely lands in Hand!
    let mut run2 = RunState::new(cat.clone(), 43);
    let k = run2.grant_card("knight", true).unwrap().instance_id;
    let egg = run2.grant_card("egg", false).unwrap().instance_id;
    let a = run2.grant_card("archer", true).unwrap().instance_id;
    run2.place_from_hand(k, 0, StackInsert::Top).unwrap();
    run2.place_from_hand(egg, 1, StackInsert::Top).unwrap();
    let FusionOutcome::Fused { location, .. } = run2.fuse(a, k).unwrap() else {
        panic!("expected Fused");
    };
    assert!(matches!(location, CardLocation::Hand { .. }));
    assert_eq!(run2.board_budget_used(), 1); // only Egg remains on board

    // 3. T2 × T1 -> T3 (Beastmaster × Dual Wielder -> Pack Leader), same-tier Discover = Tier 3.
    let bm = run2.grant_card("beastmaster", true).unwrap().instance_id;
    let dw = run2.grant_card("dual_wielder", true).unwrap().instance_id;
    let FusionOutcome::Fused {
        card_id,
        result_tier,
        discover,
        ..
    } = run2.fuse(bm, dw).unwrap()
    else {
        panic!("expected Fused");
    };
    assert_eq!(card_id, "pack_leader");
    assert_eq!(result_tier, 3);
    assert_eq!(discover.target_tier, 3);
    assert_eq!(discover.rolled_tier, 3);
    for id in &discover.choices {
        assert_eq!(cat.card(id).unwrap().tier, 3);
    }
    // Multiple pending discovers queue cleanly without overwriting!
    assert_eq!(run2.pending_discovers().len(), 2);
}

#[test]
fn undiscovered_pair_returns_structured_signal_and_partner_hints_work() {
    let mut run = RunState::new(test_catalog(), 88);

    let aw_k = run.grant_card("knight", true).unwrap().instance_id;
    let aw_egg = run.grant_card("egg", true).unwrap().instance_id;
    let plain_a = run.grant_card("archer", false).unwrap().instance_id;

    // Non-awoken card cannot fuse.
    assert_eq!(run.fuse(aw_k, plain_a), Err(RunError::RequiresAwoken(plain_a)));
    // Same instance cannot fuse with itself.
    assert_eq!(run.fuse(aw_k, aw_k), Err(RunError::SameInstance));

    // Knight + Egg has no curated recipe -> structured UndiscoveredPair, both cards untouched!
    let outcome = run.fuse(aw_k, aw_egg).unwrap();
    assert_eq!(
        outcome,
        FusionOutcome::UndiscoveredPair {
            a: "knight".into(),
            b: "egg".into()
        }
    );
    assert!(run.instance(aw_k).is_some());
    assert!(run.instance(aw_egg).is_some());
    assert!(run.current_discover().is_none());

    // Partner hint queries for Awoken Knight.
    let partners = run.known_fusion_partners_for_instance(aw_k);
    assert_eq!(
        partners,
        vec![FusionPartner {
            partner_id: "archer".into(),
            result_id: "vanguard_bow".into(),
            result_tier: 2,
        }]
    );
    // Plain (non-awoken) cards report no active fusion partners.
    assert!(run.known_fusion_partners_for_instance(plain_a).is_empty());

    // Ready fusion partners only include OTHER Awoken cards with a curated recipe.
    assert!(run.ready_fusion_partners(aw_k).is_empty());
    let aw_a = run.grant_card("archer", true).unwrap().instance_id;
    assert_eq!(run.ready_fusion_partners(aw_k), vec![aw_a]);
    assert_eq!(run.ready_fusion_partners(aw_a), vec![aw_k]);

    // Shop partner hints highlight any unsold shop slot that pairs with an owned Awoken card.
    // Force a shop slot to be "archer" by checking or rolling until present.
    let mut found_hint = false;
    for seed in 1..200 {
        let mut r = RunState::new(test_catalog(), seed);
        r.grant_card("knight", true).unwrap();
        let hints = r.shop_partner_hints();
        if let Some((slot_idx, owners)) = hints.first() {
            assert_eq!(r.shop()[*slot_idx].card_id, "archer");
            assert_eq!(owners, &vec!["knight".to_string()]);
            found_hint = true;
            break;
        }
    }
    assert!(found_hint, "expected shop partner hint for Awoken Knight");
}

#[test]
fn catalog_validation_catches_invalid_fusion_tiers_and_duplicates() {
    let bad = CardCatalog::new(
        vec![
            CatalogCard::base("a", "A", 1, UnitSpec::new("A", 1, 1)),
            CatalogCard::base("b", "B", 2, UnitSpec::new("B", 2, 2)),
            // Wrong tier (should be max(1,2)+1 = 3, not 2) and is_fusion = false!
            CatalogCard::base("ab", "AB", 2, UnitSpec::new("AB", 3, 3)),
        ],
        vec![
            FusionRecipe::new("a", "b", "ab"),
            FusionRecipe::new("b", "a", "ab"), // duplicate unordered pair
        ],
    );
    let errs = bad.validate().unwrap_err();
    assert!(errs.iter().any(|e| e.contains("duplicate fusion recipe")));
    assert!(errs.iter().any(|e| e.contains("is_fusion = true")));
    assert!(errs.iter().any(|e| e.contains("expected 3")));
}

#[test]
fn full_12_round_run_to_crown_victory_keeps_board_intact() {
    let mut run = RunState::new(test_catalog(), 2026);
    let k = run.grant_card("dual_wielder", false).unwrap().instance_id;
    run.place_from_hand(k, 0, StackInsert::Top).unwrap();

    // Rounds 1..=11: win every normal fight; board returns completely intact each round.
    for r in 1..MAX_ROUNDS {
        assert_eq!(run.round(), r);
        assert!(!run.is_crown_round());
        let snapshot_before = run.board_snapshot();
        let report = run.fight_round(&single_unit_team(4, 1, 1)).unwrap();
        assert_eq!(report.round, r);
        assert!(!report.is_crown_fight);
        assert_eq!(report.battle.outcome, Outcome::Victory);
        assert_eq!(report.lives_after, STARTING_RUN_LIVES);
        assert_eq!(report.status_after, RunStatus::InProgress);
        assert_eq!(run.board_snapshot(), snapshot_before, "board must return intact");
        assert_eq!(run.phase(), RunPhase::PostBattle(Outcome::Victory));
        // Prep actions rejected in PostBattle.
        assert_eq!(run.reroll(), Err(RunError::NotInPrep));
        run.advance_round().unwrap();
    }

    // Round 12: Crown Fight vs. Today's Champion.
    assert_eq!(run.round(), MAX_ROUNDS);
    assert!(run.is_crown_round());
    assert_eq!(run.gold(), 10);
    assert_eq!(run.tier_budget(), 12);
    let crown = run.fight_round(&single_unit_team(4, 1, 1)).unwrap();
    assert!(crown.is_crown_fight);
    assert_eq!(crown.battle.outcome, Outcome::Victory);
    assert_eq!(crown.status_after, RunStatus::CrownVictory);
    assert_eq!(run.status(), RunStatus::CrownVictory);
    assert_eq!(run.wins(), 12);
    assert_eq!(run.advance_round(), Err(RunError::RunEnded));
}

#[test]
fn run_lives_deplete_on_defeats_draws_cost_none_and_crown_rematch_works() {
    let mut run = RunState::new(test_catalog(), 314);
    assert_eq!(run.lives(), 3);

    // Draw costs 0 lives.
    let draw = run.fight_round(&empty_team()).unwrap();
    assert_eq!(draw.battle.outcome, Outcome::Draw);
    assert_eq!(run.lives(), 3);
    assert_eq!(run.draws(), 1);
    run.advance_round().unwrap();

    // 1st Defeat: 3 -> 2 lives.
    let loss1 = run.fight_round(&single_unit_team(0, 5, 5)).unwrap();
    assert_eq!(loss1.battle.outcome, Outcome::Defeat);
    assert_eq!(loss1.lives_before, 3);
    assert_eq!(loss1.lives_after, 2);
    assert_eq!(run.status(), RunStatus::InProgress);
    run.advance_round().unwrap();

    // Advance to R12 via draws to verify Crown rematch while lives > 0.
    while run.round() < MAX_ROUNDS {
        run.fight_round(&empty_team()).unwrap();
        run.advance_round().unwrap();
    }
    // 2nd Defeat on R12: 2 -> 1 life; still InProgress, advance_round stays on R12 for Crown rematch!
    let crown_loss = run.fight_round(&single_unit_team(0, 5, 5)).unwrap();
    assert!(crown_loss.is_crown_fight);
    assert_eq!(crown_loss.lives_after, 1);
    assert_eq!(run.status(), RunStatus::InProgress);
    assert_eq!(run.advance_round().unwrap(), MAX_ROUNDS);
    assert_eq!(run.crown_attempts(), 1);
    assert_eq!(run.gold(), 10);

    // 3rd Defeat: 1 -> 0 lives -> RunStatus::Defeated!
    let final_loss = run.fight_round(&single_unit_team(0, 5, 5)).unwrap();
    assert_eq!(final_loss.lives_after, 0);
    assert_eq!(final_loss.status_after, RunStatus::Defeated);
    assert_eq!(run.status(), RunStatus::Defeated);
    assert_eq!(run.losses(), 3);
    assert_eq!(run.advance_round(), Err(RunError::RunEnded));
}

#[test]
fn determinism_serde_roundtrip_and_live_foundation_catalog_bridge() {
    // 1. Determinism: same seed + same actions => identical state & battle trace.
    let run_once = || {
        let mut r = RunState::new(test_catalog(), 777);
        let b = r.buy(0).unwrap();
        r.place_from_hand(b.instance_id, 0, StackInsert::Top).unwrap();
        let report = r.fight_round(&single_unit_team(2, 1, 2)).unwrap();
        (r.shop().to_vec(), report)
    };
    let (shop_a, rep_a) = run_once();
    let (shop_b, rep_b) = run_once();
    assert_eq!(shop_a, shop_b);
    assert_eq!(rep_a, rep_b);

    // 2. Serde JSON roundtrip of RunState and BoardSnapshot.
    let mut r = RunState::new(test_catalog(), 888);
    let k = r.grant_card("knight", true).unwrap().instance_id;
    r.place_from_hand(k, 0, StackInsert::Top).unwrap();
    let snap = r.board_snapshot();
    let snap_json = serde_json::to_string(&snap).unwrap();
    let snap_back: BoardSnapshot = serde_json::from_str(&snap_json).unwrap();
    assert_eq!(snap, snap_back);

    let run_json = serde_json::to_string(&r).unwrap();
    let mut r_back: RunState = serde_json::from_str(&run_json).unwrap();
    let rep1 = r.fight_snapshot(&snap_back).unwrap();
    let rep2 = r_back.fight_snapshot(&snap_back).unwrap();
    assert_eq!(rep1, rep2);

    // 3. Bridge with Slice 1's pure_mode::pure_card_defs() & CURATED_FUSIONS.
    let defs = crate::pure_mode::pure_card_defs();
    let live_cards: Vec<CatalogCard> = defs
        .iter()
        .map(|d| CatalogCard {
            id: d.name.to_string(),
            name: d.name.to_string(),
            tier: crate::pure_mode::tier_num(d.tier),
            is_fusion: d.is_combined(),
            spec: d.unit_spec(),
            awoken_spec: None,
        })
        .collect();
    let live_fusions: Vec<FusionRecipe> = crate::pure_mode::CURATED_FUSIONS
        .iter()
        .map(|f| FusionRecipe::new(f.parent_a, f.parent_b, f.result))
        .collect();
    let live_cat = CardCatalog::new(live_cards, live_fusions);
    live_cat.validate().expect("live pure_mode catalog validates");
    let mut live_run = RunState::new(live_cat, 1234);
    let bought = live_run.buy(0).unwrap();
    live_run
        .place_from_hand(bought.instance_id, 0, StackInsert::Top)
        .unwrap();
    let champ = crate::pure_mode::daily_champion(&defs).to_stacked_team(&defs);
    let rep = live_run.fight_round(&champ).unwrap();
    assert!(!rep.battle.events.is_empty());
}
