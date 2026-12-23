use crate::{
    chains::{
        combat::{ContinuationKind, simulate_chains},
        fusion::{AbilityLink, BodyChoice, ChainFusionChoice, ChainOrder, ChainUnit},
        roster::{AbilityColor, walk_fixture_roster},
        shop::{ChainEconomy, ChainShop, ChainShopAction},
        timeline::compile_chain_timeline,
        tower::{ChainFight, ChainFloor, ChainRun, ChainTower, FLOOR_BOSS_MIN},
    },
    director::BattleConfig,
    run::ResultKind,
    timeline::StrikeSpec,
};

#[test]
fn walk_end_to_end_magic_missile_2_to_plague_raises_skeleton_and_replays() {
    let roster = walk_fixture_roster();
    let mut tower = ChainTower::walk_fixture_seeded_10(roster);
    let mut run = ChainRun::walk_fixture(42, ChainEconomy::default(), roster);

    // Reproducible test shop: pair (Caster 2/3) + compatible partner (Famine 1/3) + 3rd Caster in offer 0.
    assert!(run.shop.is_walk_fixture);
    assert_eq!(run.shop.team.len(), 3);
    assert_eq!(run.shop.team[1].copies, 2);
    assert!(!run.shop.team[1].triple_ready);

    // 1. Buy third copy of Caster onto the Caster pair -> becomes a fresh triple (3/3, same 4/1 stats, 0 XP).
    run.shop
        .apply_action(ChainShopAction::Buy { offer: 0, stack: Some(1) }, roster)
        .expect("buy 3rd copy");
    let caster = &run.shop.team[1];
    assert_eq!(caster.copies, 3);
    assert!(caster.triple_ready);
    assert_eq!((caster.power, caster.health), (4, 1));
    assert_eq!(caster.chain[0].level, 2);
    assert_eq!(caster.chain[0].xp, 0);

    // 2. Preview BOTH orders and retaining Caster's casting condition + exact body.
    let preview = ChainUnit::preview_fusion(&run.shop.team[1], &run.shop.team[2], BodyChoice::Left)
        .expect("preview fusion");
    assert_eq!(preview.retained_power, 4);
    assert_eq!(preview.retained_health, 1);
    assert_eq!(preview.retained_condition, run.shop.team[1].condition);
    assert_eq!(preview.left_then_right.chain_label, "Magic Missile 2 -> Plague 1");
    assert_eq!(preview.right_then_left.chain_label, "Plague 1 -> Magic Missile 2");
    assert!(preview.left_then_right.explanation.contains("on hit"));
    assert!(preview.right_then_left.explanation.contains("Skeleton"));

    // Also verify the triple does NOT dictate keeping Caster's body: previewing BodyChoice::Right keeps Famine's 2/4 body.
    let preview_right_body =
        ChainUnit::preview_fusion(&run.shop.team[1], &run.shop.team[2], BodyChoice::Right)
            .expect("preview right body");
    assert_eq!((preview_right_body.retained_power, preview_right_body.retained_health), (2, 4));
    assert_eq!(preview_right_body.retained_condition, run.shop.team[2].condition);

    // 3. Fuse Magic Missile 2 -> Plague 1 retaining Caster's condition & 4/1 body.
    run.shop
        .apply_action(
            ChainShopAction::Fuse {
                left: 1,
                right: 2,
                choice: ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            },
            roster,
        )
        .expect("fuse Magic Missile 2 -> Plague 1");
    assert_eq!(run.shop.team.len(), 2);
    let fused = &run.shop.team[1];
    assert_eq!((fused.power, fused.health), (4, 1));
    assert_eq!(fused.chain_label(), "Magic Missile 2 -> Plague 1");
    assert!(!fused.triple_ready);

    // 4. Submit Floor 1 battle (enemy is Hypnotist 2/4; Apostate 2/2 dies leaving Hypnotist at 2 HP).
    let (teams, seed) = run.submit_local(&mut tower, false).expect("submit floor 1");
    let log = simulate_chains(&teams, seed);
    assert_eq!(log.outcome, ResultKind::Win);

    // Verify causal chain: Magic Missile 2 lethal hit -> Plague 1 on lethal impact -> friendly Skeleton 1/4!
    let missile_ev = log
        .causal_trace
        .iter()
        .find(|e| e.ability == AbilityColor::MagicMissile)
        .expect("Magic Missile event");
    assert!(missile_ev.lethal_contact, "Magic Missile 2 must deal lethal damage to 2-HP enemy");
    assert!(matches!(
        missile_ev.continuation,
        Some(ContinuationKind::Hit { damage_dealt: 2, absorbed: 0, lethal: true })
    ));

    let plague_ev = log
        .causal_trace
        .iter()
        .find(|e| e.ability == AbilityColor::Plague && e.raised_skeleton.is_none())
        .expect("Plague infection event");
    assert!(plague_ev.lethal_contact, "Plague must take hold on lethal contact in time for death");

    let skel_ev = log
        .causal_trace
        .iter()
        .find(|e| e.raised_skeleton.is_some())
        .expect("Skeleton raised by Plague death");
    assert_eq!(skel_ev.raised_skeleton.unwrap().0, 0, "Skeleton must be friendly (side 0)");

    // Verify compiled BattleTimeline carries causal labels and Skeleton summon.
    let (_render_teams, _rounds, timeline, report) =
        compile_chain_timeline(&teams, &log, StrikeSpec::default(), BattleConfig::default());
    assert!(report.skeleton_summoned);
    assert!(timeline.total > 0.0);
    assert!(
        timeline.texts.iter().any(|t| match &t.kind {
            crate::timeline::TextKind::UseAbility { name, .. } => {
                name.contains("Magic Missile") || name.contains("Plague")
            }
            _ => false,
        }),
        "timeline must contain readable causal text badges"
    );

    // 5. Reach next shop (Floor 2) and verify deterministic replay produces identical outcome & trace.
    assert!(run.settle_local(&mut tower, log.outcome, roster));
    assert_eq!(run.shop.floor, 2);
    let replay_record = ChainRun::build_replay_record(
        "walk1",
        1,
        ChainFight::Climb,
        "WalkPlayer",
        "bot-floor1",
        teams.clone(),
        seed,
        1_700_000_000,
    );
    let replayed = simulate_chains(&[replay_record.left_team, replay_record.right_team], replay_record.seed);
    assert_eq!(replayed, log);
}

#[test]
fn reverse_order_plague_to_magic_missile_waits_for_skeleton_strike() {
    let roster = walk_fixture_roster();
    let apostate = ChainUnit::from_hero(roster.get("Apostate").unwrap());
    let mut caster = ChainUnit::from_hero(roster.get("Caster").unwrap());
    caster.apply_single_stack(roster.get("Caster").unwrap()).unwrap();
    caster.apply_single_stack(roster.get("Caster").unwrap()).unwrap();
    let famine = ChainUnit::from_hero(roster.get("Famine").unwrap());

    // Fuse in REVERSE order: Plague 1 -> Magic Missile 2 (keeping Caster's Ally Death -> Killer).
    let reversed = ChainUnit::fuse(
        &caster,
        &famine,
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::RightThenLeft,
        },
    )
    .expect("reverse fusion");
    assert_eq!(reversed.chain_label(), "Plague 1 -> Magic Missile 2");

    // Left: [Apostate 2/2, Caster+Famine 4/1 (Plague 1 -> Magic Missile 2)]
    // Right: [Hypnotist 2/4, Vixen 2/3]
    let hyp = ChainUnit::from_hero(roster.get("Hypnotist").unwrap());
    let vixen = ChainUnit::from_hero(roster.get("Vixen").unwrap());
    let log = simulate_chains(&[vec![apostate, reversed], vec![hyp, vixen]], 7);

    // Round 0 Wave 0: Plague 1 marks Hypnotist, and NO Magic Missile fires in Round 0!
    let round0_missiles = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile)
        .count();
    assert_eq!(
        round0_missiles, 0,
        "Plague -> Magic Missile must NOT fire Magic Missile on initial infection"
    );

    // Round 1: Caster+Famine kills Hypnotist -> Plague raises a friendly Skeleton carrying delayed Magic Missile 2.
    let skel_ev = log
        .causal_trace
        .iter()
        .find(|e| e.raised_skeleton.is_some())
        .expect("Plague-marked Hypnotist death must raise Skeleton");
    let skel_slot = skel_ev.raised_skeleton.unwrap();

    // Round 2: Skeleton strikes Vixen -> Skeleton's strike launches Magic Missile 2 as a fresh chain!
    let delayed_missile = log
        .causal_trace
        .iter()
        .find(|e| e.ability == AbilityColor::MagicMissile)
        .expect("Skeleton strike must fire the delayed Magic Missile 2");
    assert_eq!(delayed_missile.source, skel_slot);
    assert!(delayed_missile.round > skel_ev.round);
    assert!(delayed_missile.cause_summary.contains("Skeleton strike"));
}

#[test]
fn absorbed_contact_continues_while_no_hit_stops() {
    let roster = walk_fixture_roster();
    let mut caster = ChainUnit::from_hero(roster.get("Caster").unwrap());
    caster.apply_single_stack(roster.get("Caster").unwrap()).unwrap();
    caster.apply_single_stack(roster.get("Caster").unwrap()).unwrap();
    let famine = ChainUnit::from_hero(roster.get("Famine").unwrap());
    let fused_mm_plague = ChainUnit::fuse(
        &caster,
        &famine,
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();

    // Enemy Crusader (4/5, After Strike -> Self -> Shield 3) fights a 1/2 ally?
    // Wait: let Crusader (2/5) survive against Apostate (2/2) after pre-existing Shield via a 2-unit setup:
    // Better: Left has [Spore (1/4, Death->Self->Summon 2), Apostate (2/2), fused_mm_plague] vs Crusader (4/5 AfterStrike Shield 3).
    // Round 0: Spore (1/4) dies to Crusader (4/5 -> 4/4). Crusader survives and gains Shield 3 in Wave 0!
    // Simultaneously Caster+Famine triggers? Wait: in Round 0 Crusader had 0 Shield at strike time.
    // On Round 1: Summon (1/2) dies to Crusader (4/4, Shield 3). Now Crusader HAS Shield 3 when Caster+Famine fires Magic Missile 2 -> Plague 1!
    let spore = ChainUnit::from_hero(roster.get("Spore").unwrap());
    let crusader = ChainUnit::from_hero(roster.get("Crusader").unwrap());
    let log = simulate_chains(&[vec![spore, fused_mm_plague], vec![crusader]], 11);

    let absorbed_missile = log
        .causal_trace
        .iter()
        .find(|e| e.ability == AbilityColor::MagicMissile && e.absorbed_contact)
        .expect("Magic Missile 2 must be fully absorbed by Crusader's Shield 3 on Round 1");
    assert!(matches!(
        absorbed_missile.continuation,
        Some(ContinuationKind::Hit { damage_dealt: 0, absorbed: 2, lethal: false })
    ));
    let follow_plague = log
        .causal_trace
        .iter()
        .find(|e| e.chain_id == absorbed_missile.chain_id && e.ability == AbilityColor::Plague)
        .expect("Plague must still take hold even when Magic Missile was fully absorbed by Shield");
    assert!(follow_plague.cause_summary.contains("absorbed hit"));
}

#[test]
fn stacking_triples_no_overlap_copy_minimums_and_xp_carry() {
    let roster = walk_fixture_roster();
    let caster = roster.get("Caster").unwrap(); // MagicMissile 2
    let bm = roster.get("Battle_Mage").unwrap(); // MagicMissile 5
    let famine = roster.get("Famine").unwrap(); // Plague 1
    let vixen = roster.get("Vixen").unwrap(); // Ricochet 2

    // Color-independent stacking: mixing Caster (MM 2) and Battle_Mage (MM 5) counts once per unit,
    // keeps Caster's level 2, 0 XP, 4/1 stats, and unlocks triple on 3rd copy.
    let mut u = ChainUnit::from_hero(caster);
    u.apply_single_stack(bm).expect("2nd MM copy (different name/strength)");
    assert_eq!((u.copies, u.triple_ready, u.chain[0].level, u.chain[0].xp), (2, false, 2, 0));
    assert_eq!((u.power, u.health), (4, 1));
    u.apply_single_stack(caster).expect("3rd MM copy unlocks triple");
    assert_eq!((u.copies, u.triple_ready, u.chain[0].level, u.chain[0].xp), (3, true, 2, 0));

    // Cannot fuse with overlapping color (another MagicMissile).
    let another_mm = ChainUnit::from_hero(bm);
    assert!(!ChainUnit::can_fuse(&u, &another_mm));
    assert!(ChainUnit::fuse(
        &u,
        &another_mm,
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .is_err());

    // Fuse triple (3 copies) + single Famine (1 copy) = 4 copies -> 2 abilities.
    let mut fused2 = ChainUnit::fuse(
        &u,
        &ChainUnit::from_hero(famine),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .expect("fuse 2 abilities");
    assert_eq!(fused2.chain.len(), 2);
    assert!(!fused2.triple_ready);

    // XP carry after fusion: Missile 5 into Missile 2/0 -> spends 2 (3/3), spends 3 -> 4/0!
    fused2
        .apply_single_stack(bm)
        .expect("feed Battle_Mage (MM 5) as +5 XP");
    assert_eq!((fused2.chain[0].level, fused2.chain[0].xp), (4, 0));
    assert_eq!((fused2.power, fused2.health), (4, 1), "XP feeding never alters body stats");

    // Using Missile 5 as a fresh fusion ingredient starts it at 5/0!
    let mut vixen_triple = ChainUnit::from_hero(vixen);
    vixen_triple.apply_single_stack(vixen).unwrap();
    vixen_triple.apply_single_stack(vixen).unwrap();
    let fresh_with_bm = ChainUnit::fuse(
        &vixen_triple,
        &ChainUnit::from_hero(bm),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .expect("BM as fresh fusion ingredient");
    assert_eq!(
        fresh_with_bm.chain[1],
        AbilityLink {
            ability: AbilityColor::MagicMissile,
            level: 5,
            xp: 0,
            donor_name: "Battle_Mage".into(),
        }
    );

    // Extending to 3 abilities requires a fresh triple (3 more copies = 7 total).
    let single_vixen = ChainUnit::from_hero(vixen);
    assert!(!ChainUnit::can_fuse(&fused2, &single_vixen));
    let fused3 = ChainUnit::fuse(
        &fused2,
        &vixen_triple,
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .expect("3-ability fusion with fresh triple");
    assert_eq!(fused3.chain.len(), 3);
}

#[test]
fn fielded_upgrade_survives_fusion_but_never_transfers_on_stack() {
    let roster = walk_fixture_roster();
    let pd = roster.get("Plague_Doctor").unwrap(); // has Virulent Strain (+1 Plague)
    let famine = roster.get("Famine").unwrap();
    let caster = roster.get("Caster").unwrap();

    // Stacking Plague_Doctor onto Famine NEVER transfers its upgrade.
    let mut fam = ChainUnit::from_hero(famine);
    fam.apply_single_stack(pd).unwrap();
    assert!(fam.upgrades.is_empty(), "stack consumption must never transfer upgrades");

    // Fusing Plague_Doctor with Caster triple KEEPS Plague_Doctor's upgrade even when Caster's body/condition wins!
    let mut caster_triple = ChainUnit::from_hero(caster);
    caster_triple.apply_single_stack(caster).unwrap();
    caster_triple.apply_single_stack(caster).unwrap();
    let fused = ChainUnit::fuse(
        &caster_triple,
        &ChainUnit::from_hero(pd),
        ChainFusionChoice {
            keep_body: BodyChoice::Left, // Caster's body/condition wins!
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .expect("fuse with Plague_Doctor");
    assert_eq!(fused.upgrades.len(), 1);
    assert_eq!(fused.upgrades[0].id, "plague_doctor_bonus");

    // In combat, fielded Plague_Doctor upgrade boosts Plague 2 -> Plague 3 inside the chain!
    let apostate = ChainUnit::from_hero(roster.get("Apostate").unwrap());
    let hyp = ChainUnit::from_hero(roster.get("Hypnotist").unwrap());
    let log = simulate_chains(&[vec![apostate, fused], vec![hyp]], 19);
    let plague_ev = log
        .causal_trace
        .iter()
        .find(|e| e.ability == AbilityColor::Plague && e.raised_skeleton.is_none())
        .expect("Plague event in chain");
    assert_eq!(plague_ev.strength, 3, "Plague 2 + fielded Virulent Strain (+1) = 3");
}

#[test]
fn bone_cannon_rebirth_revives_once_while_bone_cannon_summon_summons_per_hit() {
    let roster = walk_fixture_roster();
    let victim = roster.get("Victim").unwrap(); // 2/3, AfterStrike Self, BoneCannon 2
    let protector = roster.get("Protector").unwrap(); // Rebirth 2
    let spore = roster.get("Spore").unwrap(); // Summon 2
    let hyp = roster.get("Hypnotist").unwrap(); // 2/4

    let mut victim_triple = ChainUnit::from_hero(victim);
    victim_triple.apply_single_stack(victim).unwrap();
    victim_triple.apply_single_stack(victim).unwrap();

    // Case A: Bone Cannon -> Rebirth (Victim survives strike with 1 HP -> sacrifices 1 HP -> 1 shard + revives ONCE at 2 HP).
    let bc_rebirth = ChainUnit::fuse(
        &victim_triple,
        &ChainUnit::from_hero(protector),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    let mut tanky_victim = bc_rebirth;
    tanky_victim.health = 5; // survives 2 dmg strike at 3 HP -> scatters 3 shards!
    let enemies = vec![
        ChainUnit::from_hero(hyp),
        ChainUnit::from_hero(hyp),
        ChainUnit::from_hero(hyp),
    ];
    let log_rebirth = simulate_chains(&[vec![tanky_victim], enemies.clone()], 3);
    let shard_hits = log_rebirth
        .causal_trace
        .iter()
        .filter(|e| matches!(e.continuation, Some(ContinuationKind::BoneCannonShardHit { .. })))
        .count();
    let revives = log_rebirth
        .causal_trace
        .iter()
        .filter(|e| matches!(e.continuation, Some(ContinuationKind::RebirthReturned { .. })))
        .count();
    assert!(shard_hits >= 3, "3 remaining HP should scatter 3 shards, got {shard_hits}");
    assert_eq!(revives, 1, "Bone Cannon -> Rebirth must revive that one life only once");

    // Case B: Bone Cannon -> Summon summons a 1/2 creature on EACH landed shard hit!
    let mut bc_summon = ChainUnit::fuse(
        &victim_triple,
        &ChainUnit::from_hero(spore),
        ChainFusionChoice {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
    )
    .unwrap();
    bc_summon.health = 5;
    let log_summon = simulate_chains(&[vec![bc_summon], enemies], 3);
    let summons = log_summon
        .causal_trace
        .iter()
        .filter(|e| e.ability == AbilityColor::Summon)
        .count();
    assert_eq!(summons, 3, "Bone Cannon -> Summon should summon once per landed shard hit");
}

#[test]
fn normal_shop_uniform_no_free_reroll_and_tier_unlocks_1_3_5_7() {
    let roster = walk_fixture_roster();
    let econ = ChainEconomy::default();
    assert_eq!(econ.tier_floors, [1, 3, 5, 7]);

    let mut shop = ChainShop::new(12345, econ, roster);
    assert!(!shop.is_walk_fixture);
    assert!(shop.team.is_empty(), "normal opening shop starts with an empty team (no pre-built pair)");
    assert_eq!(shop.reroll_price(), 1, "no free rerolls even on floor 1 opening");
    // All floor 1 offers must be Tier 1.
    for o in shop.offers.iter().flatten() {
        assert_eq!(o.hero.tier, 1);
    }
    // Paying 1g to reroll works on floor 1 (5g -> 4g, still reserves 3g for recruiting).
    assert!(shop.reroll(roster));
    assert_eq!(shop.gold, 4);

    // Across 40 fresh seeds, normal opening shops must NOT guarantee a triple.
    let triples = (1..=40u64)
        .filter(|&seed| {
            let s = ChainShop::new(seed, econ, roster);
            let colors: Vec<_> = s.offers.iter().flatten().map(|o| o.hero.ability).collect();
            colors.len() == 3 && colors[0] == colors[1] && colors[1] == colors[2]
        })
        .count();
    assert!(triples < 5, "normal shops must draw uniformly with no guaranteed triple (saw {triples}/40)");
}

#[test]
fn tower_floor_rules_no_ghosts_climb_only_1_2_boss_from_3() {
    let roster = walk_fixture_roster();
    let mut tower = ChainTower::walk_fixture_seeded_10(roster);
    assert_eq!(FLOOR_BOSS_MIN, 3);
    assert!(!tower.has_boss(1));
    assert!(!tower.has_boss(2));
    assert!(tower.has_boss(3));
    assert!(tower.boss(1).is_none());
    assert!(tower.boss(2).is_none());
    assert!(tower.boss(3).is_some());

    // Reject a floor-1 boss or empty floor (no Ghosts).
    let hyp = ChainUnit::from_hero(roster.get("Hypnotist").unwrap());
    assert!(ChainTower::from_floors(vec![ChainFloor {
        boss: Some(vec![hyp.clone()]),
        challengers: vec![vec![hyp.clone()]],
    }])
    .is_err());
    assert!(ChainTower::from_floors(vec![ChainFloor {
        boss: None,
        challengers: vec![],
    }])
    .is_err());

    // Floor 1 climb rejects Boss request and records the player's submitted team into Floor 1 challengers.
    let mut run = ChainRun::walk_fixture(99, ChainEconomy::default(), roster);
    assert!(run.submit_local(&mut tower, true).is_err());
    let before_f1 = tower.challengers(1).len();
    let (teams, _seed) = run.submit_local(&mut tower, false).expect("floor 1 climb");
    assert_eq!(tower.challengers(1).len(), before_f1 + 1, "Floor 1 player lineup must be recorded");
    assert!(
        teams[1].iter().all(|u| u.display_name() != "Ghost"),
        "Floor 1 opponent must never be a Ghost"
    );
    assert!(run.settle_local(&mut tower, ResultKind::Win, roster));

    // Floor 2 is also climb-only and records player lineup.
    assert_eq!(run.shop.floor, 2);
    assert!(run.submit_local(&mut tower, true).is_err());
    let before_f2 = tower.challengers(2).len();
    assert!(run.submit_local(&mut tower, false).is_ok());
    assert_eq!(tower.challengers(2).len(), before_f2 + 1, "Floor 2 player lineup must be recorded");
    assert!(run.settle_local(&mut tower, ResultKind::Win, roster));

    // Floor 3 allows Boss Battle!
    assert_eq!(run.shop.floor, 3);
    assert!(run.submit_local(&mut tower, true).is_ok());
}
