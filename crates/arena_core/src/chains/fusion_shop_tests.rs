use crate::{
    chains::{
        fusion::{
            AbilityLink, BodyChoice, ChainFusionChoice, ChainOrder, ChainUnit,
        },
        roster::{
            AbilityColor, CastingCondition, ChainHero, ChainRoster, ConditionTarget,
            ConditionTrigger, TIER_QUOTAS, TeamUpgrade, walk_fixture_roster,
        },
        shop::{ChainEconomy, ChainShop, ChainShopAction},
        tower::{ChainRun, ChainTower, active_lineup},
    },
    duel::CAPACITY,
    run::ResultKind,
};
use std::collections::{BTreeMap, HashMap};

/// Build a valid synthetic 40-hero (`14 / 10 / 9 / 7`) roster strictly for unit tests
/// (never modifying `chains_walk_fixture.json` or the Slice 2 production roster).
fn synthetic_40_roster() -> ChainRoster {
    let mut heroes = Vec::with_capacity(40);
    let mut idx = 0usize;
    for (tier_idx, &quota) in TIER_QUOTAS.iter().enumerate() {
        let tier = (tier_idx + 1) as u8;
        for slot in 0..quota {
            let ability = AbilityColor::ALL[slot % AbilityColor::ALL.len()];
            let trigger = if slot % 2 == 0 {
                ConditionTrigger::AfterStrike
            } else {
                ConditionTrigger::AllyDeath
            };
            let target = if slot % 2 == 0 {
                ConditionTarget::Opponent
            } else {
                ConditionTarget::Killer
            };
            let upgrade = if tier == 2 && slot < 3 {
                Some(TeamUpgrade {
                    id: format!("syn_up_{}", ability.short_tag()),
                    ability,
                    title: format!("{} Mastery", ability.name()),
                    description: format!("Allied {} gains +1 strength.", ability.name()),
                    bonus_strength: 1,
                })
            } else {
                None
            };
            heroes.push(ChainHero {
                name: format!("T{tier}_Hero_{idx:02}"),
                portrait: "Caster".into(),
                tier,
                power: 1 + u16::from(tier) + (slot as u16 % 3),
                health: 2 + u16::from(tier) + ((slot as u16 + 1) % 3),
                condition: CastingCondition::new(trigger, target),
                ability,
                strength: u16::from(tier) + (slot as u16 % 2),
                upgrade,
                standalone_note: format!("Synthetic T{tier} {} unit.", ability.name()),
            });
            idx += 1;
        }
    }
    let roster = ChainRoster {
        kind: "synthetic_test_40".into(),
        heroes,
    };
    roster
        .validate_production_40()
        .expect("synthetic 40-hero roster must pass 14/10/9/7 validation");
    roster
}

fn make_triple(hero: &ChainHero) -> ChainUnit {
    let mut u = ChainUnit::from_hero(hero);
    u.apply_single_stack(hero).expect("2nd copy");
    u.apply_single_stack(hero).expect("3rd copy");
    assert!(u.triple_ready);
    assert_eq!(u.copies, 3);
    u
}

#[test]
fn all_ten_colors_stack_independently_without_xp_or_stat_changes() {
    let roster = walk_fixture_roster();
    let by_color: HashMap<AbilityColor, &ChainHero> = AbilityColor::ALL
        .iter()
        .map(|&c| {
            let hero = roster
                .heroes
                .iter()
                .find(|h| h.ability == c)
                .unwrap_or_else(|| panic!("fixture missing color {c:?}"));
            (c, hero)
        })
        .collect();

    for &color in &AbilityColor::ALL {
        let hero = by_color[&color];
        let mut unit = ChainUnit::from_hero(hero);
        assert_eq!(unit.copies, 1);
        assert_eq!(unit.copies_needed_for_triple(), 2);
        assert!(!unit.triple_ready);

        // No other ability color can stack onto this unit.
        for &other in &AbilityColor::ALL {
            if other != color {
                assert!(!unit.can_accept_single_stack(by_color[&other]));
                assert!(unit.apply_single_stack(by_color[&other]).is_err());
            }
        }

        // Buying two more copies of the same color reaches 3/3 with unchanged stats, condition, level, and 0 XP.
        unit.apply_single_stack(hero).expect("2nd copy");
        assert_eq!(unit.copies, 2);
        assert_eq!(unit.copies_needed_for_triple(), 1);
        assert!(!unit.triple_ready);
        assert_eq!((unit.power, unit.health), (hero.power, hero.health));
        assert_eq!(unit.condition, hero.condition);
        assert_eq!((unit.chain[0].level, unit.chain[0].xp), (hero.strength, 0));

        unit.apply_single_stack(hero).expect("3rd copy");
        assert_eq!(unit.copies, 3);
        assert_eq!(unit.copies_needed_for_triple(), 0);
        assert!(unit.triple_ready);
        assert_eq!((unit.power, unit.health), (hero.power, hero.health));
        assert_eq!(unit.condition, hero.condition);
        assert_eq!((unit.chain[0].level, unit.chain[0].xp), (hero.strength, 0));

        // Unfused triples do not accept a 4th copy (XP feeding happens only after fusion).
        assert!(!unit.can_accept_single_stack(hero));
        assert!(unit.apply_single_stack(hero).is_err());
    }
}

#[test]
fn pre_fusion_stack_counts_once_regardless_of_name_or_strength_and_keeps_original() {
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap(); // 4/1, AllyDeath->Killer, MM 2
    let bm = roster.get("Battle_Mage").unwrap(); // 3/3, AllyDeath->Killer, MM 5

    // Direction A: stack high-strength Battle_Mage (5) onto Caster (2) -> keeps Caster (4/1, MM 2/0).
    let mut u_caster = ChainUnit::from_hero(caster);
    u_caster.apply_single_stack(bm).unwrap();
    u_caster.apply_single_stack(bm).unwrap();
    assert!(u_caster.triple_ready);
    assert_eq!(u_caster.copies, 3);
    assert_eq!((u_caster.power, u_caster.health), (4, 1));
    assert_eq!(u_caster.condition, caster.condition);
    assert_eq!(u_caster.chain[0].level, 2);
    assert_eq!(u_caster.chain[0].xp, 0);

    // Direction B: stack low-strength Caster (2) onto Battle_Mage (5) -> keeps Battle_Mage (3/3, MM 5/0).
    let mut u_bm = ChainUnit::from_hero(bm);
    u_bm.apply_single_stack(caster).unwrap();
    u_bm.apply_single_stack(caster).unwrap();
    assert!(u_bm.triple_ready);
    assert_eq!(u_bm.copies, 3);
    assert_eq!((u_bm.power, u_bm.health), (3, 3));
    assert_eq!(u_bm.condition, bm.condition);
    assert_eq!(u_bm.chain[0].level, 5);
    assert_eq!(u_bm.chain[0].xp, 0);
}

#[test]
fn team_stack_only_consumes_unstacked_singles_and_rejects_pairs_triples_or_fusions() {
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap();
    let bm = roster.get("Battle_Mage").unwrap();
    let famine = roster.get("Famine").unwrap();

    // Unstacked single (copies == 1) can stack onto a matching single or pair.
    let mut target = ChainUnit::from_hero(caster);
    let single_bm = ChainUnit::from_hero(bm);
    assert!(target.can_accept_team_stack(&single_bm));
    target.apply_team_stack(&single_bm).unwrap();
    assert_eq!(target.copies, 2);

    // A pair (copies == 2) CANNOT be consumed as a team stack onto a fresh single.
    let fresh_bm = ChainUnit::from_hero(bm);
    assert!(!fresh_bm.can_accept_team_stack(&target));

    // A triple (copies == 3) CANNOT be consumed as a team stack.
    let triple_caster = make_triple(caster);
    assert!(!fresh_bm.can_accept_team_stack(&triple_caster));

    // A fused unit CANNOT be consumed as a team stack onto another unit.
    let fused = ChainUnit::fuse(
        &triple_caster,
        &ChainUnit::from_hero(famine),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert!(!fresh_bm.can_accept_team_stack(&fused));

    // Conversely, a fused unit CAN accept an unstacked single of a matching color for +X XP!
    let mut fused_for_xp = fused;
    assert!(fused_for_xp.can_accept_team_stack(&fresh_bm));
    fused_for_xp.apply_team_stack(&fresh_bm).unwrap();
    assert_eq!((fused_for_xp.chain[0].level, fused_for_xp.chain[0].xp), (4, 0));
    assert_eq!((fused_for_xp.power, fused_for_xp.health), (4, 1));
}

#[test]
fn copy_minimums_4_7_10_double_triple_conservation_and_no_overlap() {
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap(); // MagicMissile
    let famine = roster.get("Famine").unwrap(); // Plague
    let vixen = roster.get("Vixen").unwrap(); // Ricochet
    let spore = roster.get("Spore").unwrap(); // Summon
    let rot = roster.get("Rot").unwrap(); // Swap
    let choice = ChainFusionChoice {
        keep_body: BodyChoice::Left,
        chain_order: ChainOrder::LeftThenRight,
    };

    // 2 abilities: impossible with 1+1 or 2+1 or 2+2; requires 3+1 = 4 copies.
    let single_c = ChainUnit::from_hero(caster);
    let single_f = ChainUnit::from_hero(famine);
    let mut pair_c = ChainUnit::from_hero(caster);
    pair_c.apply_single_stack(caster).unwrap();
    let mut pair_f = ChainUnit::from_hero(famine);
    pair_f.apply_single_stack(famine).unwrap();
    assert!(!ChainUnit::can_fuse(&single_c, &single_f));
    assert!(!ChainUnit::can_fuse(&pair_c, &single_f));
    assert!(!ChainUnit::can_fuse(&pair_c, &pair_f));

    let triple_c = make_triple(caster);
    let fused2 = ChainUnit::fuse(&triple_c, &single_f, choice).expect("4 copies -> 2 abilities");
    assert_eq!(fused2.chain.len(), 2);
    assert!(!fused2.triple_ready);

    // 3 abilities: impossible with fused2 + single (5 copies) or fused2 + pair (6 copies); requires 7 copies.
    let single_v = ChainUnit::from_hero(vixen);
    let mut pair_v = ChainUnit::from_hero(vixen);
    pair_v.apply_single_stack(vixen).unwrap();
    assert!(!ChainUnit::can_fuse(&fused2, &single_v));
    assert!(!ChainUnit::can_fuse(&fused2, &pair_v));

    let triple_v = make_triple(vixen);
    let fused3 = ChainUnit::fuse(&fused2, &triple_v, choice).expect("7 copies -> 3 abilities");
    assert_eq!(fused3.chain.len(), 3);
    assert!(!fused3.triple_ready);

    // 4 abilities: impossible by fusing two 2-ability non-triple fusions (4 + 4 = 8 copies).
    let other_fused2 = ChainUnit::fuse(&make_triple(vixen), &ChainUnit::from_hero(spore), choice).unwrap();
    assert!(!ChainUnit::can_fuse(&fused2, &other_fused2));

    // Legal 4 abilities with 10 copies: (3+1) + 3 + 3 = 10.
    let triple_s = make_triple(spore);
    let fused4 = ChainUnit::fuse(&fused3, &triple_s, choice).expect("10 copies -> 4 abilities");
    assert_eq!(fused4.chain.len(), 4);
    assert!(!fused4.triple_ready);

    // Double-triple fusion: fusing Triple A (3) + Triple B (3) consumes ONE triple and retains
    // the second triple eligibility so a compatible Single C (1) can join for 7 copies total!
    let triple_f = make_triple(famine);
    let mut fused_from_two_triples =
        ChainUnit::fuse(&triple_c, &triple_f, choice).expect("triple + triple");
    assert_eq!(fused_from_two_triples.chain.len(), 2);
    assert!(
        fused_from_two_triples.triple_ready,
        "fusing two fresh triples consumes one triple and preserves the second eligibility"
    );
    // Still accepts +X XP stacking on its existing colors without disturbing triple_ready!
    fused_from_two_triples
        .apply_single_stack(roster.get("Battle_Mage").unwrap())
        .unwrap();
    assert_eq!(fused_from_two_triples.chain[0].level, 4);
    assert!(fused_from_two_triples.triple_ready);
    // Joining Single Vixen (1 copy) consumes the remaining triple -> 3 abilities in 7 copies!
    let fused3_alt = ChainUnit::fuse(&fused_from_two_triples, &single_v, choice)
        .expect("6-copy double-triple + 1-copy single = 7 copies -> 3 abilities");
    assert_eq!(fused3_alt.chain.len(), 3);
    assert!(!fused3_alt.triple_ready);

    // Also 4 abilities via (3+3) + (3+1) = 10 copies!
    let triple_v2 = make_triple(vixen);
    let triple_s2 = make_triple(spore);
    let double_vs = ChainUnit::fuse(&triple_v2, &triple_s2, choice).unwrap();
    assert!(double_vs.triple_ready);
    let fused4_via_pairs = ChainUnit::fuse(&double_vs, &fused2, choice)
        .expect("(3+3) + (3+1) = 10 copies -> 4 abilities");
    assert_eq!(fused4_via_pairs.chain.len(), 4);
    assert!(!fused4_via_pairs.triple_ready);

    // Overlapping colors are ALWAYS rejected, even with a fresh triple.
    assert!(!ChainUnit::can_fuse(&fused3, &make_triple(caster)));
    assert!(!ChainUnit::can_fuse(&fused3, &make_triple(famine)));
    assert!(!ChainUnit::can_fuse(&fused3, &make_triple(vixen)));
    assert!(ChainUnit::can_fuse(&fused3, &make_triple(rot)));

    // Full 10-color chain (all 10 unique colors, 28 copies = 9*3 + 1) succeeds, and no 11th can join.
    let mut all_ten_heroes: Vec<&ChainHero> = AbilityColor::ALL
        .iter()
        .map(|&c| roster.heroes.iter().find(|h| h.ability == c).unwrap())
        .collect();
    let mut mega = ChainUnit::from_hero(all_ten_heroes.remove(0));
    for h in all_ten_heroes {
        mega = ChainUnit::fuse(&mega, &make_triple(h), choice).expect("unique color joins");
    }
    assert_eq!(mega.chain.len(), 10);
    for &c in &AbilityColor::ALL {
        let h = roster.heroes.iter().find(|h| h.ability == c).unwrap();
        assert!(!ChainUnit::can_fuse(&mega, &make_triple(h)));
    }
}

#[test]
fn independent_body_condition_and_chain_order_regardless_of_which_parent_is_triple() {
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap(); // 4/1, AllyDeath->Killer, MM 2
    let famine = roster.get("Famine").unwrap(); // 2/4, AfterStrike->Opponent, Plague 1
    let vixen = roster.get("Vixen").unwrap(); // 2/3, AfterStrike->Opponent, Ricochet 2

    // Test BOTH cases: triple on Left, and triple on Right.
    let cases = [
        (make_triple(caster), ChainUnit::from_hero(famine)),
        (ChainUnit::from_hero(caster), make_triple(famine)),
    ];

    for (left, right) in cases {
        let previews = ChainUnit::preview_both_bodies(&left, &right).expect("preview both bodies");
        assert_eq!(previews[0].keep_body, BodyChoice::Left);
        assert_eq!(previews[1].keep_body, BodyChoice::Right);
        assert_eq!((previews[0].retained_power, previews[0].retained_health), (4, 1));
        assert_eq!((previews[1].retained_power, previews[1].retained_health), (2, 4));

        // All 4 (keep_body, chain_order) choices produce 4 distinct valid units,
        // never taking max(power)/max(health) = (4, 4) or adding +1/+1.
        let mut results = Vec::new();
        for choice in ChainFusionChoice::ALL {
            let fused = ChainUnit::fuse(&left, &right, choice).expect("valid fusion choice");
            match choice.keep_body {
                BodyChoice::Left => {
                    assert_eq!((fused.power, fused.health), (4, 1));
                    assert_eq!(fused.condition, caster.condition);
                }
                BodyChoice::Right => {
                    assert_eq!((fused.power, fused.health), (2, 4));
                    assert_eq!(fused.condition, famine.condition);
                }
            }
            match choice.chain_order {
                ChainOrder::LeftThenRight => {
                    assert_eq!(fused.chain_label(), "Magic Missile 2 -> Plague 1");
                }
                ChainOrder::RightThenLeft => {
                    assert_eq!(fused.chain_label(), "Plague 1 -> Magic Missile 2");
                }
            }
            // Preview matches committed unit identically.
            let p = &previews[usize::from(choice.keep_body == BodyChoice::Right)];
            let expected = match choice.chain_order {
                ChainOrder::LeftThenRight => &p.left_then_right.unit,
                ChainOrder::RightThenLeft => &p.right_then_left.unit,
            };
            assert_eq!(&fused, expected);
            results.push(fused);
        }
        // All 4 outcomes are pairwise distinct.
        for i in 0..results.len() {
            for j in (i + 1)..results.len() {
                assert_ne!(results[i], results[j]);
            }
        }
    }

    // Intact chain order when joining an existing 2-ability chain (A -> B) with C:
    // LeftThenRight yields A -> B -> C; RightThenLeft yields C -> A -> B (never A -> C -> B).
    let ab = ChainUnit::fuse(
        &make_triple(caster),
        &ChainUnit::from_hero(famine),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    let triple_v = make_triple(vixen);
    let abc = ChainUnit::fuse(
        &ab,
        &triple_v,
        ChainFusionChoice {
            keep_body: BodyChoice::Right,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert_eq!(abc.chain_label(), "Magic Missile 2 -> Plague 1 -> Ricochet 2");
    assert_eq!((abc.power, abc.health), (2, 3));
    assert_eq!(abc.condition, vixen.condition);

    let cab = ChainUnit::fuse(
        &ab,
        &triple_v,
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::RightThenLeft,
        },
    )
    .unwrap();
    assert_eq!(cab.chain_label(), "Ricochet 2 -> Magic Missile 2 -> Plague 1");
    assert_eq!((cab.power, cab.health), (4, 1));
    assert_eq!(cab.condition, caster.condition);
}

#[test]
fn xp_carry_and_progress_retention_through_subsequent_fusions() {
    // Pure AbilityLink carry arithmetic checks.
    let mut link = AbilityLink {
        ability: AbilityColor::MagicMissile,
        level: 2,
        xp: 0,
        donor_name: "Caster".into(),
    };
    assert_eq!(link.xp_to_next_level(), 2);
    // Missile 5 into Missile 2/0 -> spends 2 (3/3), spends 3 -> 4/0.
    link.add_xp(5);
    assert_eq!((link.level, link.xp), (4, 0));
    assert_eq!(link.xp_to_next_level(), 4);

    // Partial progress carry: 2/1 + 5 -> total 6 -> spends 2 (3/4), spends 3 -> 4/1.
    let mut partial = AbilityLink {
        ability: AbilityColor::MagicMissile,
        level: 2,
        xp: 1,
        donor_name: "Caster".into(),
    };
    partial.add_xp(5);
    assert_eq!((partial.level, partial.xp), (4, 1));
    assert_eq!(partial.xp_to_next_level(), 3);

    // Multi-level burst from 1/0: +10 XP spends 1 + 2 + 3 + 4 = 10 -> 5/0.
    let mut burst = AbilityLink {
        ability: AbilityColor::Plague,
        level: 1,
        xp: 0,
        donor_name: "Famine".into(),
    };
    burst.add_xp(10);
    assert_eq!((burst.level, burst.xp), (5, 0));

    // Partial XP progress inside a fused unit is preserved verbatim across another fusion!
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap(); // MM 2
    let famine = roster.get("Famine").unwrap(); // Plague 1
    let vixen = roster.get("Vixen").unwrap(); // Ricochet 2
    let bm = roster.get("Battle_Mage").unwrap(); // MM 5

    let mut fused2 = ChainUnit::fuse(
        &make_triple(caster),
        &ChainUnit::from_hero(famine),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    // Feed Caster (MM 2) -> MM 2/0 becomes 3/0, then feed Caster (MM 2) again -> MM 3/2 (partial XP!).
    fused2.apply_single_stack(caster).unwrap();
    fused2.apply_single_stack(caster).unwrap();
    assert_eq!((fused2.chain[0].level, fused2.chain[0].xp), (3, 2));
    assert_eq!((fused2.chain[1].level, fused2.chain[1].xp), (1, 0));

    // Now fuse with Vixen triple: MM 3/2 must remain 3/2!
    let fused3 = ChainUnit::fuse(
        &fused2,
        &make_triple(vixen),
        ChainFusionChoice {
            keep_body: BodyChoice::Right,
            chain_order: ChainOrder::RightThenLeft,
        },
    )
    .unwrap();
    assert_eq!(fused3.chain[0].ability, AbilityColor::Ricochet);
    assert_eq!((fused3.chain[0].level, fused3.chain[0].xp), (2, 0));
    assert_eq!(fused3.chain[1].ability, AbilityColor::MagicMissile);
    assert_eq!((fused3.chain[1].level, fused3.chain[1].xp), (3, 2));
    assert_eq!(fused3.chain[2].ability, AbilityColor::Plague);
    assert_eq!((fused3.chain[2].level, fused3.chain[2].xp), (1, 0));

    // Using Battle_Mage (MM 5) as a fresh fusion ingredient starts it at 5/0 whether triple or non-triple.
    let bm_as_partner = ChainUnit::fuse(
        &make_triple(vixen),
        &ChainUnit::from_hero(bm),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert_eq!((bm_as_partner.chain[1].level, bm_as_partner.chain[1].xp), (5, 0));

    let bm_as_triple = ChainUnit::fuse(
        &make_triple(bm),
        &ChainUnit::from_hero(famine),
        ChainFusionChoice {
            keep_body: BodyChoice::Right,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert_eq!((bm_as_triple.chain[0].level, bm_as_triple.chain[0].xp), (5, 0));
}

#[test]
fn fielded_upgrades_survive_multi_fusions_and_never_transfer_via_any_stack_path() {
    let syn = synthetic_40_roster();
    // Synthetic T2 slots 0, 1, 2 carry upgrades for MagicMissile, Ricochet, Plague.
    let mm_donor = syn
        .heroes
        .iter()
        .find(|h| h.tier == 2 && h.ability == AbilityColor::MagicMissile && h.upgrade.is_some())
        .unwrap();
    let rc_donor = syn
        .heroes
        .iter()
        .find(|h| h.tier == 2 && h.ability == AbilityColor::Ricochet && h.upgrade.is_some())
        .unwrap();
    let t1_mm = syn
        .heroes
        .iter()
        .find(|h| h.tier == 1 && h.ability == AbilityColor::MagicMissile && h.upgrade.is_none())
        .unwrap();
    let t1_plague = syn
        .heroes
        .iter()
        .find(|h| h.tier == 1 && h.ability == AbilityColor::Plague && h.upgrade.is_none())
        .unwrap();
    let t1_summon = syn
        .heroes
        .iter()
        .find(|h| h.tier == 1 && h.ability == AbilityColor::Summon && h.upgrade.is_none())
        .unwrap();

    // 1. Pre-fusion shop stack of donor onto non-donor NEVER transfers upgrade.
    let mut plain_mm = ChainUnit::from_hero(t1_mm);
    plain_mm.apply_single_stack(mm_donor).unwrap();
    assert!(plain_mm.upgrades.is_empty());

    // 2. Pre-fusion team stack of donor onto non-donor NEVER transfers upgrade.
    let donor_unit = ChainUnit::from_hero(mm_donor);
    plain_mm.apply_team_stack(&donor_unit).unwrap();
    assert!(plain_mm.upgrades.is_empty());
    assert!(plain_mm.triple_ready);

    // 3. Post-fusion shop stack AND team stack of donor onto fused unit give +X XP ONLY, never upgrade.
    let mut plain_fused = ChainUnit::fuse(
        &plain_mm,
        &ChainUnit::from_hero(t1_plague),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert!(plain_fused.upgrades.is_empty());
    plain_fused.apply_single_stack(mm_donor).unwrap();
    assert!(plain_fused.upgrades.is_empty());
    plain_fused.apply_team_stack(&donor_unit).unwrap();
    assert!(plain_fused.upgrades.is_empty());

    // 4. Fusing donor into another unit KEEPS donor's upgrade even when the OTHER condition/body wins,
    //    and fusing AGAIN with a 2nd donor (keeping a 3rd body) preserves BOTH upgrades!
    let fused_with_up1 = ChainUnit::fuse(
        &make_triple(t1_plague),
        &ChainUnit::from_hero(mm_donor),
        ChainFusionChoice {
            keep_body: BodyChoice::Left, // t1_plague body/condition wins, NOT mm_donor!
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert_eq!(fused_with_up1.upgrades.len(), 1);
    assert_eq!(fused_with_up1.upgrades[0].ability, AbilityColor::MagicMissile);

    let fused_with_both = ChainUnit::fuse(
        &fused_with_up1,
        &make_triple(rc_donor),
        ChainFusionChoice {
            keep_body: BodyChoice::Left, // still t1_plague's body/condition!
            chain_order: ChainOrder::RightThenLeft,
        },
    )
    .unwrap();
    assert_eq!(fused_with_both.upgrades.len(), 2);

    // Even a 3rd fusion keeping t1_summon's body retains both earlier upgrades!
    let fused_4 = ChainUnit::fuse(
        &fused_with_both,
        &make_triple(t1_summon),
        ChainFusionChoice {
            keep_body: BodyChoice::Right, // t1_summon's body/condition wins!
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    assert_eq!(fused_4.upgrades.len(), 2);
    assert_eq!((fused_4.power, fused_4.health), (t1_summon.power, t1_summon.health));
}

#[test]
fn roster_40_validation_tier_unlocks_and_uniform_draws_with_no_family_slot() {
    let roster = synthetic_40_roster();
    assert_eq!(roster.heroes.len(), 40);

    // Reject wrong tier quotas (e.g. 13/11/9/7).
    let mut bad_quotas = roster.clone();
    bad_quotas.heroes[0].tier = 2;
    assert!(bad_quotas.validate_production_40().is_err());

    // Reject Tier 1 missing one of the 10 abilities.
    let mut missing_color = roster.clone();
    for h in &mut missing_color.heroes {
        if h.tier == 1 && h.ability == AbilityColor::Rebirth {
            h.ability = AbilityColor::MagicMissile;
        }
    }
    assert!(missing_color.validate_production_40().is_err());

    // Verify tier unlocks on floors 1 / 3 / 5 / 7 -> eligible counts 14 / 24 / 33 / 40.
    let econ = ChainEconomy::default();
    assert_eq!(econ.tier_floors, [1, 3, 5, 7]);
    let mut shop = ChainShop::new(77, econ, &roster);
    let expected_eligible = [
        (1, 14, 1u8),
        (2, 14, 1),
        (3, 24, 2),
        (4, 24, 2),
        (5, 33, 3),
        (6, 33, 3),
        (7, 40, 4),
        (8, 40, 4),
    ];
    for (floor, count, max_tier) in expected_eligible {
        assert_eq!(shop.floor, floor);
        assert_eq!(shop.eligible(&roster).len(), count);
        assert_eq!(econ.unlocked_tier_max(floor), max_tier);
        for offer in shop.offers.iter().flatten() {
            assert!(offer.hero.tier <= max_tier);
        }
        shop.advance(&roster);
    }

    // Statistical uniformity + with-replacement + NO family-slot/color-weighting test!
    // Put a single MagicMissile hero on the team so any hidden family slot or color bias
    // in slot 0 would immediately skew MagicMissile frequency above 1/14 (or 2/14).
    let mm_t1 = roster
        .heroes
        .iter()
        .find(|h| h.tier == 1 && h.ability == AbilityColor::MagicMissile)
        .unwrap();
    let mut slot0_counts: HashMap<String, usize> = HashMap::new();
    let mut all_counts: HashMap<String, usize> = HashMap::new();
    let mut rolls_with_duplicate_hero = 0usize;
    let total_rolls = 7_000usize;
    let mut u_shop = ChainShop::new(2026, econ, &roster);
    u_shop.team.push(ChainUnit::from_hero(mm_t1));
    u_shop.gold = 100_000;

    let f1_offers = econ.offer_count_for_floor(1);
    for _ in 0..total_rolls {
        assert!(u_shop.reroll(&roster));
        let names: Vec<&str> = u_shop
            .offers
            .iter()
            .flatten()
            .map(|o| o.hero.name.as_str())
            .collect();
        assert_eq!(names.len(), f1_offers);
        let has_dup = (0..names.len()).any(|i| ((i + 1)..names.len()).any(|j| names[i] == names[j]));
        if has_dup {
            rolls_with_duplicate_hero += 1;
        }
        *slot0_counts.entry(names[0].to_owned()).or_default() += 1;
        for n in names {
            *all_counts.entry(n.to_owned()).or_default() += 1;
        }
    }

    // With replacement on 14 units across 4 slots: P(duplicate in roll) = 1 - (13/14)*(12/14)*(11/14) ~= 37.4%.
    assert!(
        rolls_with_duplicate_hero > 2_200 && rolls_with_duplicate_hero < 3_050,
        "expected ~37.4% rolls with duplicate hero (with replacement), saw {rolls_with_duplicate_hero}/{total_rolls}"
    );

    // Every Tier-1 hero in slot 0 must appear near 7000/14 = 500 (no family slot bias!).
    assert_eq!(slot0_counts.len(), 14);
    for (name, &c) in &slot0_counts {
        assert!(
            (400..=600).contains(&c),
            "slot 0 must be uniform without family-slot bias; {name} appeared {c}/7000 (expected ~500)"
        );
    }

    // Across all 28,000 draws, chi-square for uniform(14) (df=13, mean=2000) must be reasonable (< 45).
    let expected = (total_rolls * f1_offers) as f64 / 14.0;
    let chi2: f64 = all_counts
        .values()
        .map(|&c| {
            let d = c as f64 - expected;
            d * d / expected
        })
        .sum();
    assert!(chi2 < 45.0, "Floor 1 draws deviated from uniform(14): chi2={chi2:.2}");

    // Also verify uniform(40) across ALL 4 tiers on Floor 7 (no tier weighting!).
    let mut f7_shop = ChainShop::new(9001, econ, &roster);
    for _ in 0..6 {
        f7_shop.advance(&roster);
    }
    assert_eq!(f7_shop.floor, 7);
    let f7_offers = econ.offer_count_for_floor(7);
    f7_shop.gold = 200_000;
    let mut f7_counts: HashMap<String, usize> = HashMap::new();
    let f7_rolls = 4_000usize; // 4000 * 6 offers = 24,000 draws (expected 600 per hero)
    for _ in 0..f7_rolls {
        assert!(f7_shop.reroll(&roster));
        for o in f7_shop.offers.iter().flatten() {
            *f7_counts.entry(o.hero.name.clone()).or_default() += 1;
        }
    }
    assert_eq!(f7_counts.len(), 40);
    let f7_expected = (f7_rolls * f7_offers) / 40;
    for (name, &c) in &f7_counts {
        assert!(
            ((f7_expected * 4 / 5)..=(f7_expected * 6 / 5)).contains(&c),
            "Floor 7 must draw uniformly across all 40 unlocked heroes; {name} appeared {c}/{} (expected ~{f7_expected})",
            f7_rolls * f7_offers
        );
    }
}

#[test]
fn shop_economy_buying_selling_freezing_rerolling_reordering_and_tuning_variables() {
    let roster = synthetic_40_roster();
    let econ = ChainEconomy::default();

    // 1. No free rerolls even on floor 1 opening; income & offer count curves across floors 1..=10.
    let mut shop = ChainShop::new(101, econ, &roster);
    assert_eq!(shop.floor, 1);
    assert_eq!(shop.gold, 6);
    assert_eq!(shop.offers.len(), 4);
    assert_eq!(shop.reroll_price(), 1);
    assert!(shop.can_reroll(&roster));
    assert!(shop.reroll(&roster));
    assert_eq!(shop.gold, 5);
    assert!(shop.reroll(&roster));
    assert_eq!(shop.gold, 4);
    assert!(shop.reroll(&roster));
    assert_eq!(shop.gold, 3);
    // At 3g with empty team, cannot reroll below min_recruit_price (3g).
    assert!(!shop.can_reroll(&roster));
    assert!(!shop.reroll(&roster));

    // Buy a unit (3g -> 0g); now cannot sell last unit because 0 + 1g cannot buy or reroll+buy.
    shop.apply_action(ChainShopAction::Buy { offer: 0, stack: None }, &roster)
        .expect("buy first unit");
    assert_eq!(shop.gold, 0);
    assert_eq!(shop.team.len(), 1);
    assert!(!shop.can_sell(0, &roster));
    assert!(shop.sell(0, &roster).is_err());

    // Freeze offer 1, advance to floor 2: frozen offer stays preserved, unspent gold + income (6g) added.
    let frozen_hero = shop.offers[1].as_ref().unwrap().hero.clone();
    assert!(shop.freeze(1));
    assert!(shop.offers[1].as_ref().unwrap().frozen);
    shop.advance(&roster);
    assert_eq!(shop.floor, 2);
    assert_eq!(shop.gold, 6);
    assert_eq!(shop.offers[1].as_ref().unwrap().hero, frozen_hero);
    assert!(shop.offers[1].as_ref().unwrap().frozen);
    assert!(shop.offers[0].is_some(), "sold slot refills on advance");

    // Freezing ALL offers blocks reroll (never wastes 1g on a no-op reroll).
    assert!(shop.freeze(0));
    assert!(shop.freeze(2));
    assert!(shop.freeze(3));
    assert!(!shop.can_reroll(&roster));
    assert!(!shop.reroll(&roster));
    assert_eq!(shop.gold, 6);
    // Unfreezing one offer restores rerollability while keeping the others frozen!
    assert!(shop.freeze(2)); // toggle off
    assert!(shop.can_reroll(&roster));
    assert!(shop.reroll(&roster));
    assert_eq!(shop.gold, 5);
    assert_eq!(shop.offers[1].as_ref().unwrap().hero, frozen_hero);

    // Selling last unit IS allowed when gold + sell_refund >= an offer price.
    assert!(shop.can_sell(0, &roster));
    assert_eq!(shop.sell_price(0), Some(1));
    shop.sell(0, &roster).expect("sell last unit with 5g -> 6g");
    assert_eq!(shop.gold, 6);
    assert!(shop.team.is_empty());

    // Reordering & bench (> CAPACITY = 5 units allowed in shop; active_lineup takes front 5).
    shop.gold = 30;
    for _ in 0..6 {
        shop.buy(0, None).unwrap();
        shop.reroll(&roster);
    }
    assert_eq!(shop.team.len(), 6);
    assert_eq!(active_lineup(&shop.team).len(), CAPACITY);
    let front_before = shop.team[0].display_name();
    let back_before = shop.team[5].display_name();
    shop.reorder(5, 0).expect("move bench unit to front");
    assert_eq!(shop.team[0].display_name(), back_before);
    assert_eq!(shop.team[1].display_name(), front_before);
    assert_eq!(active_lineup(&shop.team)[0].display_name(), back_before);

    // Verify income and offer count curves over floors 1..=10 (tuned in #162: 6g->7g, 4->6 offers).
    let expected_curve = [
        (1u32, 6u32, 4usize),
        (2, 6, 4),
        (3, 6, 4),
        (4, 7, 5),
        (5, 7, 5),
        (6, 7, 5),
        (7, 7, 6),
        (8, 7, 6),
        (9, 7, 6),
        (10, 7, 6),
    ];
    for (floor, inc, offers) in expected_curve {
        assert_eq!(econ.income_for_floor(floor), inc, "income on floor {floor}");
        assert_eq!(econ.offer_count_for_floor(floor), offers, "offers on floor {floor}");
    }

    // Custom tuned ChainEconomy & individual hero strength overrides!
    let custom_econ = ChainEconomy {
        prices: [2, 4, 5, 6],
        stack_prices: [1, 2, 3, 4],
        tier_floors: [1, 2, 4, 6],
        starting_gold: 8,
        base_income: 6,
        max_income: 10,
        base_offers: 4,
        max_offers: 7,
        growth_interval: 2,
        reroll_cost: 2,
        sell_refund: 2,
    };
    assert_eq!(custom_econ.offer_count_for_floor(1), 4);
    assert_eq!(custom_econ.offer_count_for_floor(3), 5);
    assert_eq!(custom_econ.income_for_floor(3), 7);
    assert_eq!(custom_econ.unlocked_tier_max(2), 2);
    assert_eq!(custom_econ.unlocked_tier_max(6), 4);
    let custom_shop = ChainShop::new(55, custom_econ, &roster);
    assert_eq!(custom_shop.gold, 8);
    assert_eq!(custom_shop.offers.len(), 4);
    assert_eq!(custom_shop.reroll_price(), 2);
    assert_eq!(custom_shop.offer_price(0, None), Some(2));
    assert_eq!(custom_shop.offer_price(0, Some(0)), Some(1));

    // Individual strength tuning via ChainRoster::with_strength_overrides.
    let wf = walk_fixture_roster();
    let mut overrides = BTreeMap::new();
    overrides.insert("Caster".to_owned(), 7);
    let tuned_roster = wf
        .with_strength_overrides(&overrides)
        .expect("override Caster strength");
    assert_eq!(tuned_roster.get("Caster").unwrap().strength, 7);
    assert_eq!(wf.get("Caster").unwrap().strength, 2, "base roster unchanged");
    // Feeding tuned Caster (strength 7) into a fused MM 2/0 spends 2 (3/5), 3 (4/2) -> 4/2!
    let mut fused = ChainUnit::fuse(
        &make_triple(wf.get("Caster").unwrap()),
        &ChainUnit::from_hero(wf.get("Famine").unwrap()),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    fused
        .apply_single_stack(tuned_roster.get("Caster").unwrap())
        .unwrap();
    assert_eq!((fused.chain[0].level, fused.chain[0].xp), (4, 2));

    // Invalid overrides rejected.
    let mut bad_zero = BTreeMap::new();
    bad_zero.insert("Caster".to_owned(), 0);
    assert!(wf.with_strength_overrides(&bad_zero).is_err());
    let mut bad_name = BTreeMap::new();
    bad_name.insert("NoSuchHero".to_owned(), 3);
    assert!(wf.with_strength_overrides(&bad_name).is_err());
}

#[test]
fn meaningful_shop_alternatives_and_unrelated_run_rules() {
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap(); // 4/1, MM 2
    let bm = roster.get("Battle_Mage").unwrap(); // 3/3, MM 5
    let famine = roster.get("Famine").unwrap(); // 2/4, Plague 1
    let pd = roster.get("Plague_Doctor").unwrap(); // 3/4, Plague 2, upgrade Virulent Strain
    let vixen = roster.get("Vixen").unwrap(); // 2/3, Ricochet 2

    // Alternative 1: Stack high-strength Battle_Mage onto Caster (2g -> keeps 4/1, MM 2, 2/3)
    //             vs Buy Battle_Mage to board (3g) + StackTeam Caster into Battle_Mage (keeps 3/3, MM 5, 2/3)!
    let mut base_shop = ChainShop::new(1, ChainEconomy::default(), roster);
    base_shop.gold = 5;
    base_shop.team = vec![ChainUnit::from_hero(caster)];
    base_shop.offers[0] = Some(crate::chains::shop::ChainOffer {
        hero: bm.clone(),
        frozen: false,
    });
    assert_eq!(base_shop.stack_targets_for_offer(0), vec![0]);

    let mut path_cheap_stack = base_shop.clone();
    path_cheap_stack.buy(0, Some(0)).unwrap();
    assert_eq!(path_cheap_stack.gold, 3);
    assert_eq!(path_cheap_stack.team[0].copies, 2);
    assert_eq!(path_cheap_stack.team[0].chain[0].level, 2);
    assert_eq!((path_cheap_stack.team[0].power, path_cheap_stack.team[0].health), (4, 1));

    let mut path_upgrade_base = base_shop.clone();
    path_upgrade_base.buy(0, None).unwrap(); // BM inserted at 0, Caster shifted to 1
    assert_eq!(path_upgrade_base.gold, 2);
    assert!(path_upgrade_base.can_stack_team(1, 0));
    path_upgrade_base.stack_team(1, 0).unwrap();
    assert_eq!(path_upgrade_base.team.len(), 1);
    assert_eq!(path_upgrade_base.team[0].copies, 2);
    assert_eq!(path_upgrade_base.team[0].chain[0].level, 5);
    assert_eq!((path_upgrade_base.team[0].power, path_upgrade_base.team[0].health), (3, 3));

    // Alternative 2: Stack Plague_Doctor onto Famine pair (2g -> immediate triple, LOSES Virulent Strain)
    //             vs Buy Plague_Doctor (3g -> keeps Virulent Strain fielded & fusible)!
    let mut fam_pair = ChainUnit::from_hero(famine);
    fam_pair.apply_single_stack(famine).unwrap();
    let mut up_shop = ChainShop::new(2, ChainEconomy::default(), roster);
    up_shop.gold = 5;
    up_shop.team = vec![fam_pair];
    up_shop.offers[0] = Some(crate::chains::shop::ChainOffer {
        hero: pd.clone(),
        frozen: false,
    });

    let mut fast_triple = up_shop.clone();
    fast_triple.buy(0, Some(0)).unwrap();
    assert!(fast_triple.team[0].triple_ready);
    assert!(fast_triple.team[0].upgrades.is_empty());

    let mut keep_donor = up_shop.clone();
    keep_donor.buy(0, None).unwrap();
    assert_eq!(keep_donor.team[0].upgrades.len(), 1);
    assert_eq!(keep_donor.team[0].upgrades[0].id, "plague_doctor_bonus");

    // Alternative 3: Triple Vixen has TWO compatible partners on team — extend existing 2-ability engine
    //                to 3 abilities OR start a second 2-ability engine alongside it!
    let fused_mm_plague = ChainUnit::fuse(
        &make_triple(caster),
        &ChainUnit::from_hero(famine),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    let mut fork_shop = ChainShop::new(3, ChainEconomy::default(), roster);
    fork_shop.team = vec![
        make_triple(vixen),
        fused_mm_plague,
        ChainUnit::from_hero(roster.get("Spore").unwrap()),
    ];
    assert_eq!(fork_shop.fusion_partners(0), vec![1, 2]);

    let mut extend_engine = fork_shop.clone();
    extend_engine
        .fuse(
            0,
            1,
            ChainFusionChoice {
                keep_body: BodyChoice::Right,
                chain_order: ChainOrder::RightThenLeft,
            },
        )
        .unwrap();
    assert_eq!(extend_engine.team[0].chain.len(), 3);
    assert_eq!(extend_engine.team.len(), 2);

    let mut second_engine = fork_shop.clone();
    second_engine
        .fuse(
            0,
            2,
            ChainFusionChoice {
                keep_body: BodyChoice::Left,
                chain_order: ChainOrder::LeftThenRight,
            },
        )
        .unwrap();
    assert_eq!(second_engine.team[0].chain.len(), 2);
    assert_eq!(second_engine.team[1].chain.len(), 2);

    // Unrelated run rules preserved: 4 lives, draws count as losses, recovery banked on floor 5
    // and spent on a later ordinary win below 4 lives.
    let mut tower = ChainTower::walk_fixture_seeded_10(roster);
    let mut run = ChainRun::walk_fixture(7, ChainEconomy::default(), roster);
    assert_eq!((run.lives, run.recoveries), (4, 0));
    // Floors 1..3 wins, Floor 4 draw (costs 1 life -> 3 lives) -> enters Floor 5 with 1 recovery banked!
    for (floor, outcome) in [
        (1, ResultKind::Win),
        (2, ResultKind::Win),
        (3, ResultKind::Win),
        (4, ResultKind::Draw),
    ] {
        assert_eq!(run.shop.floor, floor);
        run.submit_local(&mut tower, false).unwrap();
        assert!(run.settle_local(&mut tower, outcome, roster));
    }
    assert_eq!(run.shop.floor, 5);
    assert_eq!((run.lives, run.recoveries), (3, 1));
    // Win on floor 5 spends recovery to restore 4 lives!
    run.submit_local(&mut tower, false).unwrap();
    assert!(run.settle_local(&mut tower, ResultKind::Win, roster));
    assert_eq!(run.shop.floor, 6);
    assert_eq!((run.lives, run.recoveries), (4, 0));
}
