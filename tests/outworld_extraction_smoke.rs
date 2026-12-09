//! End-to-End Outworld Extraction Edge-Case & Playtest Smoke Suite (`makscee/games#40`, Mission `#35`).
//!
//! Verifies every settled rule in `DESIGN.md` (`## Outworld Extraction — Settled Vertical Slice Spec`):
//! 1. Wipe at `0 HP` → Board + Hand destroyed EXCEPT unplayed card in Safe Slot #1; playing Safe
//!    Slot #1 onto the board puts it at risk (lost on wipe).
//! 2. Free plain Common Recruit Kit recovery whenever Stash `< 4` cards (wipe can never soft-lock).
//! 3. Exit Gates at Depths `3`, `6`, and `9` banking all surviving Board + Hand cards, Ink, and
//!    remaining Belt Auras safely into Stash.
//! 4. Elite PvE granting guaranteed Aura (with Ink overflow fallback when Belt is full) + `2` True
//!    ticks (revealing `★ True` form at `3` ticks, reusing `AwokenSpec` upgrades at base Tier cost).
//! 5. Drag-to-Fuse `2 True → 1 Curated Fusion` with deterministic Rarity inheritance
//!    (`Common+Common → Rare`, `Rare+Rare → Epic`, `Epic+Epic → Legendary`, `Common+Rare → Rare`)
//!    and rejection of non-True / self / non-curated pairs.
//! 6. Salvage → Ink (`+3/+5/+8/+12`) and Ink Press Aura purchasing (`6/6/8/16/18`, 3-slot cap) +
//!    strict 1-fight burn on Fight.
//! 7. All 5 Print Marks (`FRUGAL`, `LEECH`, `STURDY`, `VOLATILE`, `HONED`) exercising real
//!    combat and budget effects inside live `OutworldState` runs.
//! 8. Hidden `?` PvP Shadows (never revealing enemy team before Fight, higher rarity odds + bonus
//!    Ink) and Depth 10 Outpost Champion victory + large Ink payout + auto-extract + rotation.
//! 9. Multi-seed expedition stress across maps and builds: zero panics, 10-slot Hand cap enforced,
//!    `3★ → 12★` rising budget enforced, Shrine `+6 HP` clamped at `20`.

use std::collections::HashSet;

use arena_of_ideas::battle::{BattleEvent, Cause, LANES, Outcome, Side};
use arena_of_ideas::cards::{AuraId, CardColor, CardDef, starter_cards};
use arena_of_ideas::outworld::{
    CHAMPION_DROP_ODDS, CardInstance, CardMark, ELITE_DROP_ODDS, ELITE_TRUE_TICKS, EXIT_DEPTHS,
    EncounterBoard, EncounterUnit, ExpeditionPhase, MAX_AURA_BELT, MAX_DEPTH, MAX_DEPART_PACK,
    MAX_EXPEDITION_HP, MAX_HAND_SLOTS, NORMAL_TRUE_TICKS, NodeId, NodeKind, OutworldError,
    OutworldState, RECRUIT_KIT_THRESHOLD, Rarity, SAFE_SLOT_INDEX, SHADOW_DROP_ODDS,
    SHRINE_HEAL_HP, SKIRMISH_DROP_ODDS, StackEdge, TRUE_FIGHTS_REQUIRED, aura_ink_price,
    depth_tier_budget, seeded_champion_pool,
};

fn def_named<'a>(defs: &'a [CardDef], name: &str) -> &'a CardDef {
    defs.iter()
        .find(|d| d.name == name)
        .unwrap_or_else(|| panic!("missing card def '{name}'"))
}

fn single_enemy_board(name: &str, lane: usize, units: Vec<EncounterUnit>) -> EncounterBoard {
    let mut lanes: [Vec<EncounterUnit>; LANES] = Default::default();
    lanes[lane] = units;
    EncounterBoard {
        name: name.to_string(),
        subtitle: "smoke-test".to_string(),
        lanes,
        auras: Vec::new(),
    }
}

/// Helper: places affordable non-Safe-Slot cards onto open/front lanes within current depth budget.
fn auto_place_from_hand(
    ow: &mut OutworldState,
    defs: &[CardDef],
    keep_safe_slot_unplayed: bool,
) {
    let start_slot = if keep_safe_slot_unplayed { 1 } else { 0 };
    for slot in start_slot..MAX_HAND_SLOTS {
        let Some((used, limit, add, lane)) = ow.expedition.as_ref().and_then(|exp| {
            let c = exp.hand[slot].as_ref()?;
            let def = defs.iter().find(|d| d.name == c.card_id)?;
            let lane = (0..LANES)
                .find(|&l| exp.board[l].is_empty())
                .unwrap_or(slot % LANES);
            Some((
                exp.board_budget_used(defs),
                exp.tier_budget(),
                c.effective_tier_cost(def),
                lane,
            ))
        }) else {
            continue;
        };
        if used + add <= limit {
            let _ = ow.place_from_hand(slot, lane, StackEdge::Above, defs);
        }
    }
}

/// Advances an expedition from Depth 1 to the specified Exit Depth (`3`, `6`, or `9`), keeping HP
/// topped via Shrines / safe pacing so we deterministically verify banking at every Exit Gate.
fn run_to_exit_depth(seed: u64, target_exit_depth: u8) {
    assert!(EXIT_DEPTHS.contains(&target_exit_depth));
    let defs = starter_cards();
    let mut ow = OutworldState::empty(seed);

    // Seed a sturdy 8-card pack (Safe Slot #1 + 7 combat cards) plus 2 cards left in Stash.
    let safe = ow.mint_card("Soulwarden", Rarity::Legendary, None, false);
    let pack_specs = [
        ("Paladin", Rarity::Epic, Some(CardMark::Leech), true),
        ("Knight", Rarity::Rare, Some(CardMark::Sturdy), true),
        ("Vanguard", Rarity::Rare, None, false),
        ("Pack Leader", Rarity::Epic, None, false),
        ("Archer", Rarity::Rare, Some(CardMark::Honed), false),
        ("Druid", Rarity::Common, None, false),
        ("Squire", Rarity::Common, None, false),
    ];
    ow.pack[SAFE_SLOT_INDEX] = Some(safe.clone());
    for (idx, (name, rar, mark, is_true)) in pack_specs.into_iter().enumerate() {
        ow.pack[idx + 1] = Some(ow.mint_card(name, rar, mark, is_true));
    }
    // Keep 2 baseline cards in Stash to verify additive banking.
    let stash_keeper_1 = ow.mint_card("Hexer", Rarity::Common, None, false);
    let stash_keeper_2 = ow.mint_card("Mimic", Rarity::Rare, None, false);
    ow.stash.push(stash_keeper_1);
    ow.stash.push(stash_keeper_2);
    let stash_before = ow.stash.len();
    ow.ink = 10;
    ow.buy_aura(AuraId::Shield).unwrap(); // 4 Ink left, 1 Shield on Belt
    let ink_before = ow.ink;

    ow.depart().unwrap();
    assert_eq!(ow.expedition.as_ref().unwrap().hp, MAX_EXPEDITION_HP);

    let mut steps = 0usize;
    loop {
        steps += 1;
        assert!(steps <= 30, "exceeded max steps reaching Depth {target_exit_depth}");
        let Some(exp) = ow.expedition.as_ref() else {
            break;
        };
        match &exp.phase {
            ExpeditionPhase::StarterDraft => {
                ow.pick_starter_draft(0, None, &defs).unwrap();
            }
            ExpeditionPhase::MapChoice => {
                let reachable = exp.reachable_nodes();
                assert!(!reachable.is_empty());
                let next_depth = exp.map.node(reachable[0]).unwrap().depth;
                if next_depth == target_exit_depth {
                    let exit_id = reachable
                        .iter()
                        .copied()
                        .find(|&id| matches!(exp.map.node(id).unwrap().kind, NodeKind::Exit))
                        .unwrap_or_else(|| {
                            panic!("Exit gate missing at Depth {target_exit_depth}")
                        });
                    let expected_cards: HashSet<u64> = exp
                        .board
                        .iter()
                        .flatten()
                        .chain(exp.hand.iter().flatten())
                        .map(|c| c.id)
                        .collect();
                    let expected_ink_earned = exp.ink_earned;
                    let expected_belt = exp.aura_belt.len();

                    ow.choose_node(exit_id).unwrap();
                    assert!(
                        ow.expedition.is_none(),
                        "Exit Gate at Depth {target_exit_depth} must complete extraction"
                    );
                    let summary = ow
                        .last_extraction
                        .as_ref()
                        .expect("ExtractionSummary populated");
                    assert_eq!(summary.depth, target_exit_depth);
                    assert!(!summary.champion_defeated);
                    assert_eq!(summary.cards_banked, expected_cards.len());
                    assert_eq!(summary.ink_banked, expected_ink_earned);
                    assert_eq!(ow.stash.len(), stash_before + expected_cards.len());
                    assert_eq!(ow.ink, ink_before + expected_ink_earned);
                    assert_eq!(ow.aura_belt.len(), expected_belt);
                    let stash_ids: HashSet<u64> = ow.stash.iter().map(|c| c.id).collect();
                    assert!(
                        expected_cards.is_subset(&stash_ids),
                        "every surviving Board + Hand card must be banked into Stash at Depth {target_exit_depth}"
                    );
                    assert!(
                        stash_ids.contains(&safe.id),
                        "Safe Slot #1 card must also bank safely on Exit"
                    );
                    return;
                }

                // Prefer Shrine or Skirmish before target exit so we keep pushing past earlier exits.
                let pick = reachable
                    .iter()
                    .copied()
                    .find(|&id| {
                        matches!(
                            exp.map.node(id).unwrap().kind,
                            NodeKind::Shrine { .. } | NodeKind::Skirmish { .. }
                        )
                    })
                    .or_else(|| {
                        reachable.iter().copied().find(|&id| {
                            !matches!(exp.map.node(id).unwrap().kind, NodeKind::Exit)
                        })
                    })
                    .unwrap_or(reachable[0]);

                // Ensure combat nodes on long smoke walks stay fair so we deterministically reach D6/D9.
                if let Some(exp_mut) = ow.expedition.as_mut()
                    && matches!(
                        exp_mut.map.nodes[pick].kind,
                        NodeKind::Skirmish { .. }
                            | NodeKind::Elite { .. }
                            | NodeKind::Shadow { .. }
                    )
                {
                    exp_mut.hp = MAX_EXPEDITION_HP;
                }
                ow.choose_node(pick).unwrap();
            }
            ExpeditionPhase::BattlePrep => {
                auto_place_from_hand(&mut ow, &defs, true);
                if ow.expedition.as_ref().unwrap().board_card_count() == 0 {
                    auto_place_from_hand(&mut ow, &defs, false);
                }
                let report = ow.fight_current_node(&defs).unwrap();
                assert!(
                    !report.wiped,
                    "smoke run to D{target_exit_depth} unexpectedly wiped at D{}",
                    report.depth
                );
            }
            ExpeditionPhase::PostBattle(_) | ExpeditionPhase::ShrineResolved { .. } => {
                ow.continue_to_map().unwrap();
            }
        }
    }
    panic!("expedition ended before reaching Depth {target_exit_depth} Exit");
}

#[test]
fn wipe_at_zero_hp_safe_slot_protection_and_recruit_kit_recovery() {
    let defs = starter_cards();

    // --- Scenario A: Unplayed Safe Slot #1 survives 0 HP wipe; Board + rest of Hand destroyed ---
    let mut ow = OutworldState::empty(0x4001);
    let prized_safe = ow.mint_card("Soulwarden", Rarity::Legendary, Some(CardMark::Frugal), false);
    let board_sac = ow.mint_card("Dragon Egg", Rarity::Rare, None, false);
    let hand_victim_1 = ow.mint_card("Knight", Rarity::Epic, None, false);
    let hand_victim_2 = ow.mint_card("Archer", Rarity::Common, None, false);

    ow.pack[SAFE_SLOT_INDEX] = Some(prized_safe.clone());
    ow.pack[1] = Some(board_sac.clone());
    ow.pack[2] = Some(hand_victim_1.clone());
    ow.pack[3] = Some(hand_victim_2.clone());
    ow.depart().unwrap();

    let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
    ow.choose_node(n0).unwrap();
    ow.place_from_hand(1, 0, StackEdge::Above, &defs).unwrap();
    {
        let exp = ow.expedition.as_mut().unwrap();
        exp.hp = 1;
        let champ = seeded_champion_pool(&defs).remove(0);
        exp.map.nodes[n0].kind = NodeKind::Skirmish {
            color: CardColor::Violet,
            encounter: champ.board,
        };
    }

    let report = ow.fight_current_node(&defs).unwrap();
    assert!(report.wiped);
    assert_eq!(report.hp_after, 0);
    assert!(ow.expedition.is_none());
    assert_eq!(
        report.safe_slot_rescued.as_ref().map(|c| c.id),
        Some(prized_safe.id)
    );
    let wipe = ow.last_wipe.as_ref().expect("WipeSummary recorded");
    assert_eq!(wipe.cards_lost, 3, "1 board + 2 non-safe Hand cards lost");
    assert_eq!(ow.stash.len(), 1);
    assert_eq!(ow.stash[0].id, prized_safe.id);

    // Stash has 1 card (< 4) → Recruit Kit recovery is immediately available and never soft-locks!
    assert!(ow.stash.len() < RECRUIT_KIT_THRESHOLD);
    assert!(ow.recruit_kit_available());
    let kit = ow.claim_recruit_kit().unwrap();
    assert_eq!(kit.len(), 4);
    assert!(
        kit.iter()
            .all(|c| c.rarity == Rarity::Common && c.mark.is_none() && !c.is_true)
    );
    assert_eq!(ow.stash.len(), 5);
    assert!(!ow.recruit_kit_available());

    // Pack recovered cards and confirm we can immediately depart & fight again!
    let ids_to_pack: Vec<u64> = ow.stash.iter().take(3).map(|c| c.id).collect();
    for id in ids_to_pack {
        ow.pack_from_stash(id).unwrap();
    }
    ow.depart().unwrap();
    assert_eq!(ow.expedition.as_ref().unwrap().hp, MAX_EXPEDITION_HP);

    // --- Scenario B: Deploying Safe Slot #1 onto the board puts it at risk (lost on wipe!) ---
    let mut ow2 = OutworldState::empty(0x4002);
    let risked_safe = ow2.mint_card("Knight", Rarity::Legendary, None, true);
    let bench_card = ow2.mint_card("Squire", Rarity::Common, None, false);
    ow2.pack[SAFE_SLOT_INDEX] = Some(risked_safe.clone());
    ow2.pack[1] = Some(bench_card.clone());
    ow2.depart().unwrap();

    let n1 = ow2.expedition.as_ref().unwrap().reachable_nodes()[0];
    ow2.choose_node(n1).unwrap();
    // Explicitly deploy Safe Slot #1 onto the board!
    ow2.place_from_hand(SAFE_SLOT_INDEX, 0, StackEdge::Above, &defs)
        .unwrap();
    assert!(ow2.expedition.as_ref().unwrap().safe_slot().is_none());
    {
        let exp = ow2.expedition.as_mut().unwrap();
        exp.hp = 1;
        let champ = seeded_champion_pool(&defs).remove(0);
        exp.map.nodes[n1].kind = NodeKind::Skirmish {
            color: CardColor::Solar,
            encounter: champ.board,
        };
    }

    let r2 = ow2.fight_current_node(&defs).unwrap();
    assert!(r2.wiped);
    assert!(
        r2.safe_slot_rescued.is_none(),
        "deployed Safe Slot #1 card is at risk and must NOT be rescued"
    );
    assert!(ow2.stash.is_empty());
    assert_eq!(ow2.last_wipe.as_ref().unwrap().cards_lost, 2);
    // Even with 0 cards in Stash, Recruit Kit immediately recovers the profile!
    assert!(ow2.recruit_kit_available());
    ow2.claim_recruit_kit().unwrap();
    assert_eq!(ow2.stash.len(), 4);
}

#[test]
fn exit_gates_at_depths_3_6_and_9_bank_all_board_and_hand_cards() {
    run_to_exit_depth(0xE003, 3);
    run_to_exit_depth(0xE006, 6);
    run_to_exit_depth(0xE009, 9);
}

#[test]
fn elite_pve_grants_guaranteed_aura_and_two_true_ticks_revealing_awoken_spec() {
    let defs = starter_cards();
    let knight_def = def_named(&defs, "Knight");
    let mut ow = OutworldState::empty(0xE117);

    // Knight starts with 0 survivals: 1 normal Skirmish (+1) + 1 Elite (+2) = 3 → reveals ★ True!
    let knight = ow.mint_card("Knight", Rarity::Rare, None, false);
    let carry = ow.mint_card("Paladin", Rarity::Legendary, None, true);
    ow.pack[0] = Some(knight.clone());
    ow.pack[1] = Some(carry.clone());
    ow.depart().unwrap();

    // Depth 1: Normal Skirmish (+1 True tick → 1/3, not True yet).
    let d1 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
    {
        let exp = ow.expedition.as_mut().unwrap();
        exp.depth = 6; // enough budget for Knight (1★) + Paladin (4★)
        exp.map.nodes[d1].kind = NodeKind::Skirmish {
            color: CardColor::Solar,
            encounter: single_enemy_board(
                "Skirmish Tick 1",
                1,
                vec![EncounterUnit::plain("Squire")],
            ),
        };
    }
    ow.choose_node(d1).unwrap();
    // Re-raise depth budget for test setup after choose_node sets depth=1.
    ow.expedition.as_mut().unwrap().depth = 6;
    ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
    ow.place_from_hand(1, 1, StackEdge::Above, &defs).unwrap();
    let r1 = ow.fight_current_node(&defs).unwrap();
    assert!(!r1.wiped);
    assert!(r1.newly_true.is_empty());
    let knight_after_1 = &ow.expedition.as_ref().unwrap().board[0][0];
    assert_eq!(knight_after_1.fights_survived, NORMAL_TRUE_TICKS);
    assert!(!knight_after_1.is_true);
    assert_eq!(knight_after_1.effective_stats(knight_def), (1, 3)); // Rare base Knight 1/3

    // Depth 2: Elite PvE (+2 True ticks → 3/3 → reveals ★ True + guaranteed Aura!).
    ow.continue_to_map().unwrap();
    let d2 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
    ow.expedition.as_mut().unwrap().map.nodes[d2].kind = NodeKind::Elite {
        color: CardColor::Solar,
        encounter: single_enemy_board(
            "Warden Elite",
            1,
            vec![EncounterUnit::plain("Squire")],
        ),
    };
    ow.choose_node(d2).unwrap();
    let r2 = ow.fight_current_node(&defs).unwrap();
    assert!(!r2.wiped);
    assert!(r2.bonus_aura.is_some(), "Elite must grant guaranteed Aura");
    assert_eq!(ow.expedition.as_ref().unwrap().aura_belt.len(), 1);
    assert!(
        r2.newly_true.contains(&knight.id),
        "1 normal + 2 Elite ticks must reveal ★ True"
    );
    let knight_after_2 = &ow.expedition.as_ref().unwrap().board[0][0];
    assert_eq!(
        knight_after_2.fights_survived,
        NORMAL_TRUE_TICKS + ELITE_TRUE_TICKS
    );
    assert!(knight_after_2.fights_survived >= TRUE_FIGHTS_REQUIRED);
    assert!(knight_after_2.is_true);
    // True form reuses AwokenSpec (Knight Awoken = 2/4, Rare +1 highest stat → 2/5) at base 1★ cost!
    assert_eq!(knight_after_2.effective_stats(knight_def), (2, 5));
    assert_eq!(knight_after_2.effective_tier_cost(knight_def), 1);

    // Belt-full fallback: winning an Elite with 3/3 Belt Auras converts guaranteed Aura into +6 Ink!
    ow.continue_to_map().unwrap();
    let d3 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
    let extra_a1 = ow.mint_aura(AuraId::Thorns);
    let extra_a2 = ow.mint_aura(AuraId::Hex);
    {
        let exp = ow.expedition.as_mut().unwrap();
        exp.aura_belt.push(extra_a1);
        exp.aura_belt.push(extra_a2);
        assert_eq!(exp.aura_belt.len(), MAX_AURA_BELT);
        exp.map.nodes[d3].kind = NodeKind::Elite {
            color: CardColor::Emerald,
            encounter: single_enemy_board(
                "Full-Belt Elite",
                1,
                vec![EncounterUnit::plain("Squire")],
            ),
        };
    }
    ow.choose_node(d3).unwrap();
    let r3 = ow.fight_current_node(&defs).unwrap();
    assert!(!r3.wiped);
    assert!(r3.bonus_aura.is_none());
    assert_eq!(
        r3.bonus_ink, 8,
        "2 base Elite Ink + 6 Ink fallback when Aura Belt is full"
    );
}

#[test]
fn drag_to_fuse_two_true_parents_and_deterministic_rarity_inheritance() {
    let mut ow = OutworldState::empty(0xF05E);

    // 1. Rare + Rare → Epic (Dual Wielder + Beastmaster → Pack Leader)
    let dw_rare = ow.mint_card("Dual Wielder", Rarity::Rare, Some(CardMark::Honed), true);
    let bm_rare = ow.mint_card("Beastmaster", Rarity::Rare, None, true);
    ow.stash.push(dw_rare.clone());
    ow.stash.push(bm_rare.clone());
    assert_eq!(
        ow.preview_stash_fusion(dw_rare.id, bm_rare.id),
        Some(("Pack Leader", Rarity::Epic))
    );
    let fused_epic = ow.fuse_stash_cards(dw_rare.id, bm_rare.id).unwrap();
    assert_eq!(fused_epic.card_id, "Pack Leader");
    assert_eq!(fused_epic.rarity, Rarity::Epic);
    assert_eq!(fused_epic.mark, Some(CardMark::Honed));
    assert!(!fused_epic.is_true);

    // 2. Epic + Epic → Legendary (Mimic + Necromancer → Lich)
    let mimic_epic = ow.mint_card("Mimic", Rarity::Epic, None, true);
    let necro_epic = ow.mint_card("Necromancer", Rarity::Epic, Some(CardMark::Frugal), true);
    ow.stash.push(mimic_epic.clone());
    ow.stash.push(necro_epic.clone());
    let fused_leg = ow.fuse_stash_cards(mimic_epic.id, necro_epic.id).unwrap();
    assert_eq!(fused_leg.card_id, "Lich");
    assert_eq!(fused_leg.rarity, Rarity::Legendary);
    assert_eq!(fused_leg.mark, Some(CardMark::Frugal));

    // 3. Common + Rare → Rare (Knight + Archer → Vanguard)
    let knight_common = ow.mint_card("Knight", Rarity::Common, None, true);
    let archer_rare = ow.mint_card("Archer", Rarity::Rare, None, true);
    ow.stash.push(knight_common.clone());
    ow.stash.push(archer_rare.clone());
    let fused_rare = ow.fuse_stash_cards(knight_common.id, archer_rare.id).unwrap();
    assert_eq!(fused_rare.card_id, "Vanguard");
    assert_eq!(fused_rare.rarity, Rarity::Rare);

    // 4. Common + Common → Rare (Squire + Druid → Thornblade)
    let squire_c = ow.mint_card("Squire", Rarity::Common, None, true);
    let druid_c = ow.mint_card("Druid", Rarity::Common, None, true);
    ow.stash.push(squire_c.clone());
    ow.stash.push(druid_c.clone());
    let fused_c_c = ow.fuse_stash_cards(squire_c.id, druid_c.id).unwrap();
    assert_eq!(fused_c_c.card_id, "Thornblade");
    assert_eq!(fused_c_c.rarity, Rarity::Rare);

    // 5. Reject non-True parent, self-fusion, and non-curated pairs cleanly.
    let non_true = ow.mint_card("Squire", Rarity::Epic, None, false);
    let true_squire = ow.mint_card("Squire", Rarity::Epic, None, true);
    let true_archer = ow.mint_card("Archer", Rarity::Epic, None, true);
    ow.stash.push(non_true.clone());
    ow.stash.push(true_squire.clone());
    ow.stash.push(true_archer.clone());
    assert_eq!(
        ow.fuse_stash_cards(true_squire.id, true_squire.id),
        Err(OutworldError::FusionRequiresDistinctCards)
    );
    assert_eq!(
        ow.fuse_stash_cards(non_true.id, true_archer.id),
        Err(OutworldError::FusionRequiresTrueParents)
    );
    assert!(matches!(
        ow.fuse_stash_cards(true_squire.id, true_archer.id),
        Err(OutworldError::FusionNoCuratedRecipe { .. })
    ));
}

#[test]
fn salvage_to_ink_press_and_one_fight_aura_burn() {
    let defs = starter_cards();
    let mut ow = OutworldState::empty(0x14C0);

    // Verify exact Salvage → Ink payout across all 4 Rarities (+3 / +5 / +8 / +12 = 28 Ink).
    let cards = [
        (ow.mint_card("Squire", Rarity::Common, None, false), 3u32),
        (ow.mint_card("Knight", Rarity::Rare, None, false), 5u32),
        (ow.mint_card("Reaper", Rarity::Epic, None, false), 8u32),
        (ow.mint_card("Paladin", Rarity::Legendary, None, false), 12u32),
    ];
    let mut expected_ink = 0u32;
    for (c, expected_gain) in cards {
        let id = c.id;
        ow.stash.push(c);
        let gain = ow.salvage_stash_card(id).unwrap();
        assert_eq!(gain, expected_gain);
        expected_ink += expected_gain;
        assert_eq!(ow.ink, expected_ink);
    }
    assert_eq!(ow.ink, 28);

    // Buy 3 auras (Shield 6 + Hex 8 + Armor 16 exceeds 28 → check InsufficientInk first, then Thorns 6 + Shield 6 + Armor 16 = 28!).
    ow.buy_aura(AuraId::Shield).unwrap(); // 22 left
    ow.buy_aura(AuraId::Hex).unwrap(); // 14 left
    assert!(matches!(
        ow.buy_aura(AuraId::Armor),
        Err(OutworldError::InsufficientInk { have: 14, need: 16 })
    ));
    ow.buy_aura(AuraId::Thorns).unwrap(); // 8 left, Belt now full 3/3!
    assert_eq!(ow.ink, 8);
    assert_eq!(ow.aura_belt.len(), MAX_AURA_BELT);
    assert_eq!(
        ow.buy_aura(AuraId::Shield),
        Err(OutworldError::AuraBeltFull { max: MAX_AURA_BELT })
    );

    // Add a fighter, depart, arm a lane aura (Shield) + reject wrong placement, and verify 1-fight burn!
    let paladin = ow.mint_card("Paladin", Rarity::Epic, None, true);
    ow.pack[0] = Some(paladin);
    // Replace Belt[2] with Team Armor to test Team placement rules too.
    ow.aura_belt[2] = ow.mint_aura(AuraId::Armor);
    ow.depart().unwrap();

    let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
    ow.expedition.as_mut().unwrap().map.nodes[n0].kind = NodeKind::Skirmish {
        color: CardColor::Solar,
        encounter: single_enemy_board("Aura Burn Check", 0, vec![EncounterUnit::plain("Squire")]),
    };
    ow.choose_node(n0).unwrap();
    ow.expedition.as_mut().unwrap().depth = 4;
    ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();

    // Lane aura needs a lane; team aura rejects a lane.
    assert_eq!(ow.arm_belt_aura(0, None), Err(OutworldError::AuraNeedsLane));
    assert_eq!(
        ow.arm_belt_aura(2, Some(0)),
        Err(OutworldError::AuraIsTeamWide)
    );
    ow.arm_belt_aura(0, Some(0)).unwrap(); // Shield on Lane 0
    ow.arm_belt_aura(1, None).unwrap(); // Armor (Team, shifted from index 2 to 1)
    assert_eq!(ow.expedition.as_ref().unwrap().aura_belt.len(), 1);
    assert_eq!(ow.expedition.as_ref().unwrap().armed_auras.len(), 2);

    let report = ow.fight_current_node(&defs).unwrap();
    assert_eq!(report.auras_burned, 2);
    assert!(
        ow.expedition.as_ref().unwrap().armed_auras.is_empty(),
        "armed Belt Auras must burn after 1 fight"
    );
    assert_eq!(
        ow.expedition.as_ref().unwrap().aura_belt.len(),
        1,
        "unspent Belt Aura remains available for later fights"
    );

    // Verify all 5 Ink Press prices match spec.
    assert_eq!(aura_ink_price(AuraId::Shield), 6);
    assert_eq!(aura_ink_price(AuraId::Thorns), 6);
    assert_eq!(aura_ink_price(AuraId::Hex), 8);
    assert_eq!(aura_ink_price(AuraId::Armor), 16);
    assert_eq!(aura_ink_price(AuraId::Vengeance), 18);
}

#[test]
fn all_five_print_marks_exercise_real_effects_in_outworld_runs() {
    let defs = starter_cards();
    let vampire_def = def_named(&defs, "Vampire"); // Tier III (3★)

    // 1. FRUGAL: Tier III Vampire costs 2★ instead of 3★ → fits alongside a 1★ Squire in Depth 1 (3★ budget)!
    {
        let mut ow = OutworldState::empty(0x5001);
        let frugal_vamp = ow.mint_card("Vampire", Rarity::Common, Some(CardMark::Frugal), false);
        let squire = ow.mint_card("Squire", Rarity::Common, None, false);
        assert_eq!(frugal_vamp.effective_tier_cost(vampire_def), 2);
        ow.pack[0] = Some(frugal_vamp);
        ow.pack[1] = Some(squire);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.choose_node(n0).unwrap();
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        ow.place_from_hand(1, 1, StackEdge::Above, &defs).unwrap();
        assert_eq!(ow.expedition.as_ref().unwrap().board_budget_used(&defs), 3);
    }

    // 2. LEECH: +1 Expedition HP on kill propagated into carry-over Expedition HP.
    {
        let mut ow = OutworldState::empty(0x5002);
        let leech_berserker = ow.mint_card("Berserker", Rarity::Rare, Some(CardMark::Leech), false);
        ow.pack[0] = Some(leech_berserker);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.expedition.as_mut().unwrap().map.nodes[n0].kind = NodeKind::Skirmish {
            color: CardColor::Crimson,
            encounter: single_enemy_board(
                "Leech Targets",
                0,
                vec![EncounterUnit::plain("Squire"), EncounterUnit::plain("Squire")],
            ),
        };
        ow.choose_node(n0).unwrap();
        ow.expedition.as_mut().unwrap().hp = 14;
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        assert!(report.hp_after > 14, "LEECH must restore Expedition HP on kill");
        assert_eq!(ow.expedition.as_ref().unwrap().hp, report.hp_after);
    }

    // 3. STURDY: Survives lethal at 1 HP once per battle.
    {
        let mut ow = OutworldState::empty(0x5003);
        let sturdy_squire = ow.mint_card("Squire", Rarity::Common, Some(CardMark::Sturdy), false);
        ow.pack[0] = Some(sturdy_squire);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.expedition.as_mut().unwrap().map.nodes[n0].kind = NodeKind::Skirmish {
            color: CardColor::Crimson,
            encounter: single_enemy_board(
                "Heavy Hitter",
                0,
                vec![EncounterUnit {
                    card_id: "Berserker".into(),
                    rarity: Rarity::Epic,
                    mark: None,
                    is_true: false,
                }],
            ),
        };
        ow.choose_node(n0).unwrap();
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        let sturdy_count = report
            .battle
            .events
            .iter()
            .filter(|e| matches!(e, BattleEvent::SturdySurvived { unit, .. } if unit.side == Side::You))
            .count();
        assert_eq!(sturdy_count, 1, "STURDY must save Squire at 1 HP exactly once");
    }

    // 4. VOLATILE: On death, deals 1 ability damage to the opposite enemy.
    {
        let mut ow = OutworldState::empty(0x5004);
        let vol_squire = ow.mint_card("Squire", Rarity::Common, Some(CardMark::Volatile), false);
        ow.pack[0] = Some(vol_squire);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.expedition.as_mut().unwrap().map.nodes[n0].kind = NodeKind::Skirmish {
            color: CardColor::Solar,
            encounter: single_enemy_board(
                "Volatile Target",
                0,
                vec![EncounterUnit {
                    card_id: "Treant".into(),
                    rarity: Rarity::Common,
                    mark: None,
                    is_true: false,
                }],
            ),
        };
        ow.choose_node(n0).unwrap();
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        assert!(
            report.battle.events.iter().any(|e| matches!(
                e,
                BattleEvent::Damaged {
                    unit,
                    amount: 1,
                    cause: Cause::Ability,
                    ..
                } if unit.side == Side::Enemy && unit.lane == 0
            )),
            "VOLATILE must deal 1 ability damage to opposite enemy on death"
        );
    }

    // 5. HONED: +1 direct face damage on unopposed strikes into enemy Expedition HP.
    {
        let mut ow = OutworldState::empty(0x5005);
        let honed_archer = ow.mint_card("Archer", Rarity::Common, Some(CardMark::Honed), false);
        ow.pack[0] = Some(honed_archer);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.expedition.as_mut().unwrap().map.nodes[n0].kind = NodeKind::Skirmish {
            color: CardColor::Emerald,
            encounter: single_enemy_board("Off-Lane Enemy", 4, vec![EncounterUnit::plain("Druid")]),
        };
        ow.choose_node(n0).unwrap();
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        let face_hit = report
            .battle
            .events
            .iter()
            .find_map(|e| match e {
                BattleEvent::FaceStrike {
                    attacker, damage, ..
                } if attacker.side == Side::You => Some(*damage),
                _ => None,
            })
            .expect("unopposed HONED Archer must land FaceStrike");
        assert_eq!(face_hit, 3, "HONED 2-PWR Archer must deal 3 direct face damage");
    }
}

#[test]
fn hidden_pvp_shadows_never_spoil_and_depth_10_champion_victory_pays_out_and_rotates() {
    let defs = starter_cards();
    let mut ow = OutworldState::empty(0xC001);
    let initial_champ_id = ow.active_champion.id.clone();

    // Verify drop odds strictly increase across Skirmish < Shadow < Elite < Champion.
    const {
        assert!(SKIRMISH_DROP_ODDS.legendary_bps < SHADOW_DROP_ODDS.legendary_bps);
        assert!(SHADOW_DROP_ODDS.legendary_bps < ELITE_DROP_ODDS.legendary_bps);
        assert!(ELITE_DROP_ODDS.legendary_bps < CHAMPION_DROP_ODDS.legendary_bps);
    }

    // Every Shadow node on the generated 10-depth chart must report `is_hidden() == true`.
    let shadow_nodes: Vec<NodeId> = ow
        .preview_map
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Shadow { .. }))
        .map(|n| n.id)
        .collect();
    assert!(!shadow_nodes.is_empty(), "map must include Hidden PvP Shadows");
    for id in &shadow_nodes {
        let node = ow.preview_map.node(*id).unwrap();
        assert!(
            node.kind.is_hidden(),
            "PvP Shadow node {id} must stay strictly hidden before Fight"
        );
    }
    // Non-Shadow combat nodes (Skirmish / Elite / Champion) are 100% visible!
    for node in &ow.preview_map.nodes {
        match node.kind {
            NodeKind::Shadow { .. } => assert!(node.kind.is_hidden()),
            NodeKind::Skirmish { .. } | NodeKind::Elite { .. } | NodeKind::Champion { .. } => {
                assert!(!node.kind.is_hidden());
            }
            NodeKind::Shrine { .. } | NodeKind::Exit => assert!(!node.kind.is_hidden()),
        }
    }

    // Build a 12★ Counter Squad specifically tuned to beat Depth 10 Outpost Champion (and a Shadow first).
    let squad = [
        ("Soulwarden", Rarity::Legendary, Some(CardMark::Leech), false), // 4★
        ("Pack Leader", Rarity::Legendary, Some(CardMark::Honed), false), // 3★
        ("Battle Mage", Rarity::Legendary, Some(CardMark::Frugal), false), // 3★ (4★ - 1★ FRUGAL)
        ("Vanguard", Rarity::Epic, Some(CardMark::Sturdy), false),       // 2★
    ];
    for (idx, (name, rar, mark, is_true)) in squad.into_iter().enumerate() {
        ow.pack[idx] = Some(ow.mint_card(name, rar, mark, is_true));
    }
    ow.ink = 20;
    ow.buy_aura(AuraId::Armor).unwrap(); // 4 Ink left, Team Armor on Belt
    ow.depart().unwrap();

    // 1. Enter a Hidden Depth 1 Shadow node, verify hidden before Fight, win + collect bonus Ink & 2 loot.
    let d1_shadow = ow
        .expedition
        .as_ref()
        .unwrap()
        .reachable_nodes()
        .into_iter()
        .find(|&id| {
            matches!(
                ow.expedition.as_ref().unwrap().map.node(id).unwrap().kind,
                NodeKind::Shadow { .. }
            )
        })
        .expect("Depth 1 must offer a Hidden PvP Shadow");
    ow.choose_node(d1_shadow).unwrap();
    assert!(
        ow.expedition
            .as_ref()
            .unwrap()
            .current_map_node()
            .unwrap()
            .kind
            .is_hidden()
    );
    // Depth 1 budget = 3★ → place Frugal Battle Mage (3★).
    ow.place_from_hand(2, 0, StackEdge::Above, &defs).unwrap();
    let r_shadow = ow.fight_current_node(&defs).unwrap();
    assert!(!r_shadow.wiped);
    assert_eq!(r_shadow.outcome, Outcome::Victory);
    assert_eq!(r_shadow.bonus_ink, 4, "Hidden Shadow awards +4 bonus Ink");
    assert_eq!(r_shadow.loot_added.len(), 2, "Hidden Shadow drops 2 cards");

    // 2. March all the way to Depth 10 Outpost Champion and defeat it!
    ow.continue_to_map().unwrap();
    let mut safety = 0usize;
    while let Some(exp) = ow.expedition.as_ref() {
        safety += 1;
        assert!(safety <= 40);
        match &exp.phase {
            ExpeditionPhase::StarterDraft => {
                ow.pick_starter_draft(0, None, &defs).unwrap();
            }
            ExpeditionPhase::MapChoice => {
                let reachable = exp.reachable_nodes();
                let next_depth = exp.map.node(reachable[0]).unwrap().depth;
                if next_depth == MAX_DEPTH {
                    let champ_id = reachable[0];
                    assert!(matches!(
                        exp.map.node(champ_id).unwrap().kind,
                        NodeKind::Champion { .. }
                    ));
                    assert!(!exp.map.node(champ_id).unwrap().kind.is_hidden());
                    ow.expedition.as_mut().unwrap().hp = MAX_EXPEDITION_HP;
                    ow.choose_node(champ_id).unwrap();
                    // Deploy remaining counter squad up to 12★ + Team Armor!
                    auto_place_from_hand(&mut ow, &defs, false);
                    if !ow.expedition.as_ref().unwrap().aura_belt.is_empty() {
                        let _ = ow.arm_belt_aura(0, None);
                    }
                    let r_champ = ow.fight_current_node(&defs).unwrap();
                    assert_eq!(
                        r_champ.outcome,
                        Outcome::Victory,
                        "12★ counter squad + Team Armor must defeat Depth 10 Champion"
                    );
                    assert_eq!(r_champ.bonus_ink, 25, "Depth 10 Champion grants +25 Crown Ink");
                    assert!(ow.expedition.is_none(), "Champion victory auto-extracts to Outpost");
                    assert_eq!(ow.champions_defeated, 1);
                    assert_ne!(
                        ow.active_champion.id, initial_champ_id,
                        "Outpost Champion must rotate after defeat"
                    );
                    let summary = ow.last_extraction.as_ref().expect("ExtractionSummary");
                    assert!(summary.champion_defeated);
                    assert_eq!(summary.depth, MAX_DEPTH);
                    assert!(
                        summary.ink_banked >= 29,
                        "must bank Shadow Ink + Champion 25 Ink (got {})",
                        summary.ink_banked
                    );
                    assert!(ow.ink >= 33, "4 starting Ink + >=29 banked Ink");
                    return;
                }
                // Pick any non-Exit node to march forward to Depth 10.
                let pick = reachable
                    .iter()
                    .copied()
                    .find(|&id| {
                        matches!(
                            exp.map.node(id).unwrap().kind,
                            NodeKind::Shrine { .. } | NodeKind::Skirmish { .. }
                        )
                    })
                    .or_else(|| {
                        reachable.iter().copied().find(|&id| {
                            !matches!(exp.map.node(id).unwrap().kind, NodeKind::Exit)
                        })
                    })
                    .unwrap_or(reachable[0]);
                ow.expedition.as_mut().unwrap().hp = MAX_EXPEDITION_HP;
                ow.choose_node(pick).unwrap();
            }
            ExpeditionPhase::BattlePrep => {
                auto_place_from_hand(&mut ow, &defs, false);
                let r = ow.fight_current_node(&defs).unwrap();
                assert!(!r.wiped, "counter squad must survive depth {}", r.depth);
            }
            ExpeditionPhase::PostBattle(_) | ExpeditionPhase::ShrineResolved { .. } => {
                ow.continue_to_map().unwrap();
            }
        }
    }
    panic!("expedition ended before Depth 10 Champion");
}

#[test]
fn multi_seed_expedition_invariants_budget_hand_cap_and_shrine_clamp() {
    let defs = starter_cards();
    for seed in [0xA2E4_0036u64, 0x1001, 0x2026, 0xCAFE_BABE, 0xDEAD_BEEF] {
        let mut ow = OutworldState::new(seed);
        assert_eq!(ow.pack_count(), MAX_DEPART_PACK);
        assert_eq!(ow.pack[8], None);
        assert_eq!(ow.pack[9], None);

        ow.depart().unwrap();
        let exp = ow.expedition.as_ref().unwrap();
        assert_eq!(exp.hp, MAX_EXPEDITION_HP);
        assert_eq!(exp.open_hand_slots(), 2);

        // Verify all 10 depths exist with rising 3★ → 12★ budgets and Exit Gates at 3, 6, 9.
        for d in 1..=MAX_DEPTH {
            assert_eq!(depth_tier_budget(d), u32::from(d) + 2);
            assert!(!exp.map.nodes_at_depth(d).is_empty());
        }
        for exit_d in EXIT_DEPTHS {
            assert!(
                exp.map
                    .nodes_at_depth(exit_d)
                    .iter()
                    .any(|n| matches!(n.kind, NodeKind::Exit))
            );
        }

        // Verify Shrine heals +6 HP clamped at 20.
        let n0 = exp.reachable_nodes()[0];
        {
            let exp_mut = ow.expedition.as_mut().unwrap();
            exp_mut.hp = 16;
            exp_mut.map.nodes[n0].kind = NodeKind::Shrine {
                heal_hp: SHRINE_HEAL_HP,
            };
        }
        ow.choose_node(n0).unwrap();
        assert_eq!(ow.expedition.as_ref().unwrap().hp, MAX_EXPEDITION_HP);
        assert_eq!(
            ow.expedition.as_ref().unwrap().phase,
            ExpeditionPhase::ShrineResolved {
                healed: 4,
                hp_after: MAX_EXPEDITION_HP
            }
        );

        // Verify 10-slot Hand cap holds even when loot drops arrive on a full Hand.
        ow.continue_to_map().unwrap();
        let d2 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        let filler1 = CardInstance {
            id: 900_001,
            card_id: "Squire".into(),
            rarity: Rarity::Common,
            mark: None,
            fights_survived: 0,
            is_true: false,
            print_seed: 1,
            battle_token: None,
        };
        let filler2 = CardInstance {
            id: 900_002,
            card_id: "Archer".into(),
            rarity: Rarity::Common,
            mark: None,
            fights_survived: 0,
            is_true: false,
            print_seed: 2,
            battle_token: None,
        };
        {
            let exp_mut = ow.expedition.as_mut().unwrap();
            exp_mut.hand[8] = Some(filler1);
            exp_mut.hand[9] = Some(filler2);
            exp_mut.map.nodes[d2].kind = NodeKind::Skirmish {
                color: CardColor::Solar,
                encounter: single_enemy_board("Cap Check", 0, vec![EncounterUnit::plain("Squire")]),
            };
        }
        ow.choose_node(d2).unwrap();
        // Place 1 card (frees 1 Hand slot), then fill it back via a 2-drop Shadow so 1 drops + 1 overflows cleanly.
        ow.place_from_hand(1, 0, StackEdge::Above, &defs).unwrap();
        assert!(ow.expedition.as_ref().unwrap().board_budget_used(&defs) <= depth_tier_budget(2));
        let report = ow.fight_current_node(&defs).unwrap();
        assert!(!report.wiped);
        assert!(ow.expedition.as_ref().unwrap().hand_count() <= MAX_HAND_SLOTS);
    }
}
