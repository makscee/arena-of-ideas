use crate::{
    chains::{
        combat::{
            ChainBoardSnapshot, ContinuationKind, FATIGUE_START, simulate_chains,
            simulate_chains_with_side_seeds,
        },
        fusion::{AbilityLink, BodyChoice, ChainFusionChoice, ChainOrder, ChainUnit},
        roster::{
            AbilityColor, CastingCondition, ConditionTarget, ConditionTrigger, TeamUpgrade,
            walk_fixture_roster,
        },
        shop::{ChainEconomy, ChainShop, ChainShopAction},
        timeline::compile_chain_timeline,
        tower::{
            ChainFight, ChainFloor, ChainRun, ChainTower, ChainTowerSeed, FLOOR_BOSS_MIN,
            validate_chain_team,
        },
    },
    director::BattleConfig,
    run::ResultKind,
    tier_one::Slot,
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
            crate::timeline::TextKind::ChainLink { cause, .. } => {
                cause.contains("Magic Missile") || cause.contains("Plague")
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
    // Paying 1g to reroll works on floor 1 (6g -> 5g, still reserves 3g for recruiting).
    assert!(shop.reroll(roster));
    assert_eq!(shop.gold, econ.starting_gold - econ.reroll_cost);

    // Across 40 fresh seeds, normal opening shops must NOT guarantee a triple.
    let triples = (1..=40u64)
        .filter(|&seed| {
            let s = ChainShop::new(seed, econ, roster);
            let mut counts = std::collections::HashMap::new();
            for o in s.offers.iter().flatten() {
                *counts.entry(o.hero.ability).or_insert(0usize) += 1;
            }
            counts.values().any(|&c| c >= 3)
        })
        .count();
    assert!(triples < 6, "normal shops must draw uniformly with no guaranteed triple (saw {triples}/40)");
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

// ---------------------------------------------------------------------------
// Slice 3 (#157) worked combat & ability chains regression tests
// ---------------------------------------------------------------------------

fn custom_unit(
    name: &str,
    power: u16,
    health: u16,
    trigger: ConditionTrigger,
    target: ConditionTarget,
    chain: &[(AbilityColor, u16)],
) -> ChainUnit {
    ChainUnit {
        bases: vec![name.to_owned()],
        portraits: vec!["Caster".to_owned()],
        tier: 1,
        power,
        health,
        condition: CastingCondition::new(trigger, target),
        chain: chain
            .iter()
            .map(|&(ability, level)| AbilityLink {
                ability,
                level,
                xp: 0,
                donor_name: name.to_owned(),
            })
            .collect(),
        copies: 1,
        triple_ready: false,
        printed_strength: chain.first().map_or(1, |&(_, l)| l),
        upgrades: Vec::new(),
    }
}

fn mirror_outcome(o: ResultKind) -> ResultKind {
    match o {
        ResultKind::Win => ResultKind::Loss,
        ResultKind::Loss => ResultKind::Win,
        ResultKind::Draw => ResultKind::Draw,
        ResultKind::Stalled => ResultKind::Stalled,
    }
}

fn assert_boards_mirrored(a: &ChainBoardSnapshot, b: &ChainBoardSnapshot, label: &str) {
    assert_eq!(a.order[0], b.order[1], "{label}: order[0] vs mirrored order[1]");
    assert_eq!(a.order[1], b.order[0], "{label}: order[1] vs mirrored order[0]");
    for side in 0..2 {
        let other = 1 - side;
        assert_eq!(
            a.units[side].len(),
            b.units[other].len(),
            "{label}: unit count side {side}"
        );
        for (ua, ub) in a.units[side].iter().zip(b.units[other].iter()) {
            assert_eq!(ua.name, ub.name, "{label}: name mismatch");
            assert_eq!(ua.power, ub.power, "{label}: power mismatch on {}", ua.name);
            assert_eq!(ua.health, ub.health, "{label}: health mismatch on {}", ua.name);
            assert_eq!(ua.shield, ub.shield, "{label}: shield mismatch on {}", ua.name);
            assert_eq!(ua.plague, ub.plague, "{label}: plague mismatch on {}", ua.name);
            assert_eq!(
                ua.feast_mark, ub.feast_mark,
                "{label}: feast_mark mismatch on {}",
                ua.name
            );
            assert_eq!(
                ua.rebirth_hp, ub.rebirth_hp,
                "{label}: rebirth_hp mismatch on {}",
                ua.name
            );
            assert_eq!(ua.alive, ub.alive, "{label}: alive mismatch on {}", ua.name);
            assert_eq!(
                ua.is_skeleton, ub.is_skeleton,
                "{label}: is_skeleton mismatch on {}",
                ua.name
            );
        }
    }
}

fn assert_seat_swap_symmetric(left: Vec<ChainUnit>, right: Vec<ChainUnit>, seeds: [u32; 2], label: &str) {
    let ab = simulate_chains_with_side_seeds(&[left.clone(), right.clone()], seeds);
    let ba = simulate_chains_with_side_seeds(&[right, left], [seeds[1], seeds[0]]);
    assert_eq!(
        ab.outcome,
        mirror_outcome(ba.outcome),
        "{label}: outcome asymmetry ({:?} vs {:?})",
        ab.outcome,
        ba.outcome
    );
    assert_eq!(
        ab.rounds.len(),
        ba.rounds.len(),
        "{label}: round count asymmetry"
    );
    if let (Some(fa), Some(fb)) = (ab.final_board(), ba.final_board()) {
        assert_boards_mirrored(fa, fb, label);
    }
}

#[test]
fn strike_first_after_strike_requires_survival_and_no_opening_cast() {
    // Plain 3/3 mirror with AfterStrike abilities: both die on strike, ZERO abilities fire.
    let a = custom_unit(
        "A",
        3,
        3,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 3)],
    );
    let b = custom_unit(
        "B",
        3,
        3,
        ConditionTrigger::AfterStrike,
        ConditionTarget::Opponent,
        &[(AbilityColor::MagicMissile, 5)],
    );
    let log_trade = simulate_chains(&[vec![a.clone()], vec![b.clone()]], 1);
    assert_eq!(log_trade.outcome, ResultKind::Draw);
    assert!(
        log_trade.causal_trace.is_empty(),
        "no automatic opening cast and no AfterStrike when both fronts die: {:?}",
        log_trade.causal_trace
    );

    // Give A 4 HP: A survives strike at 1 HP and gets AfterStrike Shield; B dies and never casts.
    let mut a_tanky = a;
    a_tanky.health = 4;
    let log_win = simulate_chains(&[vec![a_tanky.clone()], vec![b.clone()]], 1);
    assert_eq!(log_win.outcome, ResultKind::Win);
    assert_eq!(log_win.causal_trace.len(), 1);
    assert_eq!(log_win.causal_trace[0].ability, AbilityColor::Shield);
    assert_eq!(log_win.causal_trace[0].owner, Slot(0, 0));

    // Seat-swap orientation check.
    assert_seat_swap_symmetric(vec![a_tanky], vec![b], [11, 22], "after_strike_survival");
}

#[test]
fn no_hit_means_no_impact_continuation_for_dead_or_missing_target() {
    // Front 2/2 vs 2/2 trade -> Killer is already dead -> AllyDeath -> Killer -> MM 2 -> Plague 1
    // lands NO hit, so Plague MUST NOT fire and NO Skeleton is raised.
    let vanguard = custom_unit(
        "Vanguard",
        2,
        2,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 1)],
    );
    let sniper = custom_unit(
        "Sniper",
        4,
        1,
        ConditionTrigger::AllyDeath,
        ConditionTarget::Killer,
        &[(AbilityColor::MagicMissile, 2), (AbilityColor::Plague, 1)],
    );
    let enemy_front = vanguard.clone();
    let enemy_back = custom_unit(
        "Back",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 1)],
    );

    let log = simulate_chains(&[vec![vanguard, sniper], vec![enemy_front, enemy_back]], 5);
    assert!(
        !log.causal_trace
            .iter()
            .any(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile),
        "dead Killer must produce no Magic Missile hit in Round 0"
    );
    assert!(
        !log.causal_trace
            .iter()
            .any(|e| e.round == 0 && e.ability == AbilityColor::Plague),
        "no hit means no Plague impact continuation"
    );

    // Also test EnemyDeath -> FrontEnemy when last enemy dies (no living enemy exists).
    let front_win = custom_unit(
        "FrontWin",
        3,
        4,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 1)],
    );
    let overkill = custom_unit(
        "Overkill",
        2,
        2,
        ConditionTrigger::EnemyDeath,
        ConditionTarget::FrontEnemy,
        &[(AbilityColor::MagicMissile, 2), (AbilityColor::Plague, 1)],
    );
    let solo_enemy = custom_unit(
        "Solo",
        1,
        2,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 1)],
    );
    let log2 = simulate_chains(&[vec![front_win, overkill], vec![solo_enemy]], 5);
    assert_eq!(log2.outcome, ResultKind::Win);
    assert!(
        !log2
            .causal_trace
            .iter()
            .any(|e| e.ability == AbilityColor::MagicMissile || e.ability == AbilityColor::Plague),
        "missing FrontEnemy must produce zero hit/continuation events"
    );
}

#[test]
fn ricochet_repeated_hits_carry_chain_and_stop_when_enemies_gone() {
    // Ricochet 3 -> Plague 1 against [1/2, 1/2]:
    // Strike leaves enemy front at 1 HP (and striker alive).
    // Hit 1 kills enemy 0 (lethal -> Plague infects -> Skeleton 1).
    // Hit 2 & 3 kill enemy 1 (lethal -> Plague infects -> Skeleton 2).
    let ric_plague = custom_unit(
        "RicPlague",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::Opponent,
        &[(AbilityColor::Ricochet, 3), (AbilityColor::Plague, 1)],
    );
    let e0 = custom_unit(
        "E0",
        1,
        2,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 1)],
    );
    let e1 = custom_unit(
        "E1",
        1,
        2,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 1)],
    );
    let log = simulate_chains(&[vec![ric_plague.clone()], vec![e0.clone(), e1]], 17);
    assert_eq!(log.outcome, ResultKind::Win);
    let ric_hits = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Ricochet)
        .count();
    let plague_hits = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Plague && e.raised_skeleton.is_none())
        .count();
    let skeletons = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.raised_skeleton.is_some())
        .count();
    assert_eq!(ric_hits, 3, "all 3 Ricochet hits must land across 3 total enemy HP");
    assert_eq!(plague_hits, 3, "each landed Ricochet hit must carry Plague");
    assert_eq!(skeletons, 2, "both Plague-infected lethal targets must raise friendly Skeletons");

    // Against lone 2-HP enemy (1 HP left after strike): only 1 hit lands, then stops!
    let log_lone = simulate_chains(&[vec![ric_plague], vec![e0]], 17);
    let lone_hits = log_lone
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Ricochet)
        .count();
    let lone_plagues = log_lone
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Plague && e.raised_skeleton.is_none())
        .count();
    assert_eq!(lone_hits, 1, "Ricochet must stop once no living enemies remain");
    assert_eq!(lone_plagues, 1, "no further continuation when no hit lands");
}

#[test]
fn plague_subsequent_turn_tick_triggers_reactions_and_skeleton_strikes_persist() {
    // 1. Plague 2 applied on Round 0 must NOT tick on Round 0; it ticks on Round 1,
    //    killing a 2-HP enemy at end of Round 1, raising a Skeleton, and triggering EnemyDeath!
    let plaguemancer = custom_unit(
        "Plaguemancer",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::Opponent,
        &[(AbilityColor::Plague, 2)],
    );
    let watcher = custom_unit(
        "Watcher",
        1,
        5,
        ConditionTrigger::EnemyDeath,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 2)],
    );
    let victim = custom_unit(
        "Victim",
        1,
        4,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 0)],
    );
    let mut victim = victim;
    victim.chain.clear();
    let log = simulate_chains(&[vec![plaguemancer, watcher], vec![victim]], 3);
    assert_eq!(log.outcome, ResultKind::Win);
    // Round 0: strike (victim 4->3), Wave 0 applies Plague 2 (new -> no Round 0 tick!).
    assert!(
        !log.causal_trace
            .iter()
            .any(|e| e.round == 0 && e.cause_summary.contains("Plague tick")),
        "newly applied Plague must not tick on the same turn"
    );
    // Round 1: strike (victim 3->2), Wave 0 applies +2 Plague, end-of-turn tick deals old 2 -> lethal!
    let tick_ev = log
        .causal_trace
        .iter()
        .find(|e| e.round == 1 && e.cause_summary.contains("Plague tick"))
        .expect("Plague must tick on subsequent turn (Round 1)");
    assert!(tick_ev.lethal_contact);
    assert!(
        log.causal_trace
            .iter()
            .any(|e| e.round == 1 && e.raised_skeleton == Some(Slot(0, 2))),
        "Plague tick death must raise friendly Skeleton"
    );
    assert!(
        log.causal_trace
            .iter()
            .any(|e| e.round == 1 && e.owner == Slot(0, 1) && e.ability == AbilityColor::Shield),
        "end-of-turn Plague tick death must trigger EnemyDeath reaction wave"
    );

    // 2. Persistent Skeleton strikes: Skeleton carrying Plague -> MagicMissile 1 strikes twice
    //    across two rounds and launches a fresh MagicMissile chain on BOTH strikes!
    let caster = custom_unit(
        "PlagueMM",
        2,
        1,
        ConditionTrigger::Death,
        ConditionTarget::Killer,
        &[(AbilityColor::Plague, 1), (AbilityColor::MagicMissile, 1)],
    );
    let meat = custom_unit(
        "Meat",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[],
    );
    let e_front = custom_unit(
        "EFront",
        1,
        3,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[],
    );
    let e_tank = custom_unit(
        "ETank",
        1,
        6,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[],
    );
    // Round 0: caster (2/1) dies to e_front (1/3 -> 1/1), marks e_front with Plague 1 -> MM 1.
    // Round 1: meat (1/5) kills e_front (1/1) -> raises Skeleton (1/4) at front of Left!
    // Round 2: Skeleton (1/4) strikes e_tank (1/6 -> 1/5) -> fires MM 1 (e_tank -> 1/4)!
    // Round 3: Skeleton (1/3) strikes e_tank (1/4 -> 1/3) -> fires MM 1 AGAIN (e_tank -> 1/2)!
    let log2 = simulate_chains(&[vec![caster, meat], vec![e_front, e_tank]], 9);
    let skel_missiles: Vec<_> = log2
        .causal_trace
        .iter()
        .filter(|e| e.ability == AbilityColor::MagicMissile && e.cause_summary.contains("Skeleton strike"))
        .collect();
    assert!(
        skel_missiles.len() >= 2,
        "Skeleton must fire delayed MagicMissile on each subsequent strike, got {}",
        skel_missiles.len()
    );
    assert_ne!(
        skel_missiles[0].round, skel_missiles[1].round,
        "delayed Skeleton strikes must fire across separate rounds as fresh chains"
    );
}

#[test]
fn shield_delayed_absorption_both_orientations_and_participants() {
    // 1. Shield 3 -> MagicMissile 2: does NOT fire when cast; when enemy strikes and Shield
    //    absorbs, records ShieldAbsorbed and hits the ATTACKER (not bearer).
    let shield_mm = custom_unit(
        "ShieldMM",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 3), (AbilityColor::MagicMissile, 2)],
    );
    let enemy = custom_unit(
        "Enemy",
        2,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[],
    );
    let log = simulate_chains(&[vec![shield_mm], vec![enemy.clone()]], 7);
    assert!(
        !log.causal_trace
            .iter()
            .any(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile),
        "Shield -> MagicMissile must NOT fire when Shield is granted on Round 0"
    );
    let absorb_ev = log
        .causal_trace
        .iter()
        .find(|e| matches!(e.continuation, Some(ContinuationKind::ShieldAbsorbed { absorbed: 2 })))
        .expect("Round 1 strike must emit ShieldAbsorbed { absorbed: 2 }");
    assert_eq!(absorb_ev.source, Slot(0, 0));
    assert_eq!(absorb_ev.target, Slot(1, 0));
    let mm_ev = log
        .causal_trace
        .iter()
        .find(|e| e.round == 1 && e.ability == AbilityColor::MagicMissile)
        .expect("Shield absorption must trigger MagicMissile 2 on Round 1");
    assert_eq!(mm_ev.target, Slot(1, 0), "Shield -> MagicMissile must hit the attacker");

    // 2. Reverse orientation: MagicMissile 2 -> Shield 3 hits enemy and shields FRIENDLY carrier (not enemy!).
    let mm_shield = custom_unit(
        "MMShield",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::Opponent,
        &[(AbilityColor::MagicMissile, 2), (AbilityColor::Shield, 3)],
    );
    let log_rev = simulate_chains(&[vec![mm_shield], vec![enemy]], 7);
    let shield_ev = log_rev
        .causal_trace
        .iter()
        .find(|e| e.round == 0 && e.ability == AbilityColor::Shield)
        .expect("MagicMissile -> Shield must grant Shield on Round 0");
    assert_eq!(
        shield_ev.target,
        Slot(0, 0),
        "MagicMissile -> Shield must shield the friendly carrier, never the enemy"
    );
}

#[test]
fn betray_forces_neighbor_hits_and_continues_only_on_actual_hits() {
    // Enemy line: [E0 1/3, E1 2/4, E2 1/2]. Ally casts Betray 1 -> Plague 1 on E1 (HighestHpEnemy).
    // E1 hits E0 (3->1) and E2 (2->0, lethal!). Both hits carry Plague 1; E2 raises a Skeleton!
    let front = custom_unit("Front", 1, 1, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let deceptor = custom_unit(
        "Deceptor",
        1,
        5,
        ConditionTrigger::AllyDeath,
        ConditionTarget::HighestHpEnemy,
        &[(AbilityColor::Betray, 1), (AbilityColor::Plague, 1)],
    );
    let e0 = custom_unit("E0", 1, 3, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let e1 = custom_unit("E1", 2, 4, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let e2 = custom_unit("E2", 1, 2, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);

    let log = simulate_chains(&[vec![front.clone(), deceptor.clone()], vec![e0, e1.clone(), e2]], 13);
    let betray_hits: Vec<_> = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && matches!(e.continuation, Some(ContinuationKind::BetrayHit { .. })))
        .collect();
    assert_eq!(betray_hits.len(), 2, "middle enemy E1 must strike both neighbors E0 and E2");
    let plagues_r0: Vec<_> = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Plague && e.raised_skeleton.is_none())
        .collect();
    assert_eq!(plagues_r0.len(), 2, "each forced Betray hit must carry Plague");
    assert!(
        log.causal_trace
            .iter()
            .any(|e| e.round == 0 && e.raised_skeleton == Some(Slot(0, 2))),
        "lethal Betray -> Plague hit on E2 must raise a friendly Skeleton"
    );

    // Lone enemy (no neighbors): 0 Betray hits -> 0 Plague continuations!
    let log_lone = simulate_chains(&[vec![front, deceptor], vec![e1]], 13);
    assert!(
        !log_lone
            .causal_trace
            .iter()
            .any(|e| e.round == 0 && (e.ability == AbilityColor::Betray || e.ability == AbilityColor::Plague)),
        "lone enemy has no neighbors, so Betray produces no hits and no continuation"
    );
}

#[test]
fn swap_displaces_without_edge_pingpong_and_continues_at_each_exchange() {
    let swapper = |strength: u16, target: ConditionTarget| {
        custom_unit(
            "Swapper",
            1,
            5,
            ConditionTrigger::AfterStrike,
            target,
            &[(AbilityColor::Swap, strength), (AbilityColor::MagicMissile, 1)],
        )
    };
    let dummy = |name: &str| custom_unit(name, 1, 5, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);

    // 1. Swap 2 on front of [E0, E1, E2]: displaces E0 -> [E1, E2, E0], 2 exchanges, 2 missiles (E1, E2).
    let log3 = simulate_chains(
        &[vec![swapper(2, ConditionTarget::Opponent)], vec![dummy("E0"), dummy("E1"), dummy("E2")]],
        1,
    );
    let swaps3: Vec<_> = log3
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Swap)
        .collect();
    let mm3: Vec<_> = log3
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile)
        .collect();
    assert_eq!(swaps3.len(), 2);
    assert_eq!(mm3.len(), 2);
    assert_eq!(mm3[0].target, Slot(1, 1));
    assert_eq!(mm3[1].target, Slot(1, 2));
    assert_eq!(log3.rounds[0].waves[0].after.order[1], vec![1, 2, 0]);

    // 2. Swap 3 on front of [E0, E1] (only 2 units): displaces once to [E1, E0] and STOPS (no ping-pong!).
    let log2 = simulate_chains(
        &[vec![swapper(3, ConditionTarget::Opponent)], vec![dummy("E0"), dummy("E1")]],
        1,
    );
    let swaps2 = log2
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Swap)
        .count();
    let mm2 = log2
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile)
        .count();
    assert_eq!(swaps2, 1, "Swap 3 on 2-unit line must perform 1 displacement without ping-pong");
    assert_eq!(mm2, 1, "only 1 actual exchange means 1 continuation");
    assert_eq!(log2.rounds[0].waves[0].after.order[1], vec![1, 0]);

    // 3. Swap 2 on LastEnemy of [E0, E1, E2]: pulls E2 forward to [E2, E0, E1], 2 exchanges!
    let log_last = simulate_chains(
        &[vec![swapper(2, ConditionTarget::LastEnemy)], vec![dummy("E0"), dummy("E1"), dummy("E2")]],
        1,
    );
    assert_eq!(log_last.rounds[0].waves[0].after.order[1], vec![2, 0, 1]);

    // 4. Swap 2 on lone [E0]: 0 exchanges -> 0 continuations!
    let log1 = simulate_chains(
        &[vec![swapper(2, ConditionTarget::Opponent)], vec![dummy("E0")]],
        1,
    );
    assert!(
        !log1
            .causal_trace
            .iter()
            .any(|e| e.round == 0 && (e.ability == AbilityColor::Swap || e.ability == AbilityColor::MagicMissile)),
        "lone target cannot exchange positions, so no Swap or continuation fires"
    );
}

#[test]
fn feast_steals_hp_from_prey_and_striking_ally_takes_over_chain() {
    // Round 0: Sacrificial Front (1/1) dies to Prey (1/6).
    //   Backline Addict (1/2, AllyDeath -> FrontEnemy, Feast 2 -> BoneCannon 2) marks Prey (now 1/5).
    // Round 1: Mid Fighter (1/4) strikes Prey (1/5):
    //   Strike leaves Fighter at 3 HP, Prey at 4 HP.
    //   Feast steals 2 HP from Prey (Prey 4->2 HP, Fighter 3->5 HP!) and Fighter takes over as carrier!
    //   BoneCannon 2 sacrifices Fighter (5 HP -> up to 2 shards against 2 enemies), NOT Addict!
    let sac = custom_unit("Sac", 1, 1, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let fighter = custom_unit("Fighter", 1, 4, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let addict = custom_unit(
        "Addict",
        1,
        2,
        ConditionTrigger::AllyDeath,
        ConditionTarget::FrontEnemy,
        &[(AbilityColor::Feast, 2), (AbilityColor::BoneCannon, 2)],
    );
    let prey = custom_unit("Prey", 1, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let backup = custom_unit("Backup", 1, 5, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);

    let log = simulate_chains(&[vec![sac, fighter, addict], vec![prey, backup]], 21);

    // Verify Feast stole 2 HP from Prey and gave +2 HP to Fighter.
    let feast_stolen = log
        .causal_trace
        .iter()
        .find(|e| e.round == 1 && matches!(e.continuation, Some(ContinuationKind::FeastStolen { stolen: 2 })))
        .expect("Round 1 must emit FeastStolen { stolen: 2 }");
    assert_eq!(feast_stolen.source, Slot(0, 1), "Fighter is the striking ally taking over");
    assert_eq!(feast_stolen.target, Slot(1, 0), "Prey is the target losing HP");

    // Verify BoneCannon sacrificed Fighter at its post-Feast 5 HP (3 + 2), NOT Addict!
    let bc_sac = log
        .causal_trace
        .iter()
        .find(|e| e.round == 1 && matches!(e.continuation, Some(ContinuationKind::BoneCannonSacrifice { sacrificed_hp: 5 })))
        .expect("Feast -> BoneCannon must sacrifice Fighter at post-Feast 5 HP");
    assert_eq!(bc_sac.source, Slot(0, 1), "Fighter must be sacrificed, not Addict");
    assert!(
        log.rounds[1].waves.last().unwrap().after.get(Slot(0, 2)).unwrap().alive,
        "backline Addict must remain alive when Fighter took over the chain"
    );
    // Prey went 6 -> 5 (R0) -> 4 (R1 strike) -> 2 (Feast steal) -> 0 (2-dmg BoneCannon shard)!
    assert!(
        !log.rounds[1].waves.last().unwrap().after.get(Slot(1, 0)).unwrap().alive,
        "Prey must have lost 2 HP to Feast steal and died to the 2-dmg shard"
    );
}

#[test]
fn summon_continues_with_summon_as_carrier_for_bone_cannon_shield_and_missile() {
    let e0 = custom_unit("E0", 1, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let e1 = custom_unit("E1", 1, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let e2 = custom_unit("E2", 1, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);

    // 1. Summon 3 -> BoneCannon 2 on alive caster (4/1): prioritizes 1/3 summon (3 shards), caster survives!
    let front_die = custom_unit("Die", 1, 1, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let caster = custom_unit(
        "Caster",
        4,
        1,
        ConditionTrigger::AllyDeath,
        ConditionTarget::FrontEnemy,
        &[(AbilityColor::Summon, 3), (AbilityColor::BoneCannon, 2)],
    );
    let log = simulate_chains(&[vec![front_die.clone(), caster], vec![e0.clone(), e1.clone(), e2.clone()]], 5);
    let sac = log
        .causal_trace
        .iter()
        .find(|e| e.round == 0 && matches!(e.continuation, Some(ContinuationKind::BoneCannonSacrifice { sacrificed_hp: 3 })))
        .expect("Summon 3 -> BoneCannon must prioritize and sacrifice the 1/3 summon");
    assert_eq!(sac.source, Slot(0, 2), "sacrificed carrier must be the summoned creature");
    let shards = log
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && matches!(e.continuation, Some(ContinuationKind::BoneCannonShardHit { .. })))
        .count();
    assert_eq!(shards, 3, "3-HP summon must fire 3 shards at 3 distinct enemies");
    assert!(
        log.rounds[0].waves.last().unwrap().after.get(Slot(0, 1)).unwrap().alive,
        "original Caster must stay alive when summon took over as carrier"
    );

    // 2. Summon 2 -> Shield 2: shields the newly summoned 1/2 creature!
    let summoner_sh = custom_unit(
        "SumSh",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 2), (AbilityColor::Shield, 2)],
    );
    let log_sh = simulate_chains(&[vec![summoner_sh], vec![e0.clone()]], 5);
    let sh_ev = log_sh
        .causal_trace
        .iter()
        .find(|e| e.round == 0 && e.ability == AbilityColor::Shield)
        .expect("Summon -> Shield must shield the summoned creature");
    assert_eq!(sh_ev.target, Slot(0, 1));
    assert_eq!(log_sh.rounds[0].waves[0].after.get(Slot(0, 1)).unwrap().shield, 2);

    // 3. Summon 2 -> MagicMissile 2: shoots the ENEMY, never its own newly summoned 1/2 creature!
    let summoner_mm = custom_unit(
        "SumMM",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 2), (AbilityColor::MagicMissile, 2)],
    );
    let log_mm = simulate_chains(&[vec![summoner_mm], vec![e0]], 5);
    let mm_ev = log_mm
        .causal_trace
        .iter()
        .find(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile)
        .expect("Summon -> MagicMissile must shoot opposing enemy");
    assert_eq!(mm_ev.target.0, 1, "Summon -> MagicMissile must never shoot its own summon");
    assert!(log_mm.rounds[0].waves[0].after.get(Slot(0, 1)).unwrap().alive);
}

#[test]
fn bone_cannon_carrier_guards_and_multi_hop_rebirth_without_pair_recipes() {
    let e0 = custom_unit("E0", 2, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let e1 = custom_unit("E1", 2, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let e2 = custom_unit("E2", 2, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);

    // 1. Dead owner (Death -> Self -> BoneCannon 2) with living backline ally:
    //    carrier is absent/dead -> MUST NOT sacrifice enemy or substitute unrelated ally!
    let dead_bc = custom_unit(
        "DeadBC",
        1,
        2,
        ConditionTrigger::Death,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::BoneCannon, 2)],
    );
    let bystander = custom_unit(
        "Bystander",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[],
    );
    let log_absent = simulate_chains(&[vec![dead_bc, bystander.clone()], vec![e0.clone(), e1.clone()]], 3);
    assert!(
        !log_absent
            .causal_trace
            .iter()
            .any(|e| e.ability == AbilityColor::BoneCannon),
        "BoneCannon with dead carrier must neither sacrifice enemy nor substitute unrelated ally"
    );
    assert!(
        log_absent.rounds[0].struck.get(Slot(0, 1)).unwrap().alive,
        "unrelated bystander ally must remain untouched"
    );

    // 2. Commander (AllyDeath -> FrontEnemy -> BoneCannon 3): sacrifices Commander (friendly carrier),
    //    NEVER sacrifices FrontEnemy!
    let sac_front = custom_unit("Sac", 1, 2, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let commander = custom_unit(
        "Commander",
        5,
        3,
        ConditionTrigger::AllyDeath,
        ConditionTarget::FrontEnemy,
        &[(AbilityColor::BoneCannon, 3)],
    );
    let log_cmd = simulate_chains(&[vec![sac_front, commander], vec![e0.clone(), e1.clone(), e2.clone()]], 3);
    let cmd_sac = log_cmd
        .causal_trace
        .iter()
        .find(|e| matches!(e.continuation, Some(ContinuationKind::BoneCannonSacrifice { sacrificed_hp: 3 })))
        .expect("Commander must sacrifice itself");
    assert_eq!(cmd_sac.source, Slot(0, 1), "must sacrifice friendly Commander, never FrontEnemy");

    // 3. Multi-hop BoneCannon 2 -> MagicMissile 1 -> Rebirth 3 (ZERO pair recipes!):
    //    Scatters 3 shards, fires 3 MagicMissiles, and STILL revives carrier ONCE at 3 HP!
    let multi = custom_unit(
        "MultiHop",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[
            (AbilityColor::BoneCannon, 2),
            (AbilityColor::MagicMissile, 1),
            (AbilityColor::Rebirth, 3),
        ],
    );
    let log_multi = simulate_chains(&[vec![multi], vec![e0, e1, e2]], 3);
    let shards = log_multi
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && matches!(e.continuation, Some(ContinuationKind::BoneCannonShardHit { .. })))
        .count();
    let missiles = log_multi
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::MagicMissile)
        .count();
    let revives = log_multi
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && matches!(e.continuation, Some(ContinuationKind::RebirthReturned { hp: 3 })))
        .count();
    assert_eq!(shards, 3, "3 remaining HP scatters 3 shards");
    assert_eq!(missiles, 3, "each shard continues to MagicMissile");
    assert_eq!(revives, 1, "Rebirth catches the sacrificed carrier ONCE even through MagicMissile");
    assert_eq!(
        log_multi.rounds[0].waves[0].after.get(Slot(0, 0)).unwrap().health,
        3
    );
}

#[test]
fn one_death_triggers_many_simultaneous_events_cleanly_and_symmetrically() {
    // One front ally dies to enemy front (2 HP left) while 4 reactions fire simultaneously in Wave 0:
    // - Fallen ally's own Death -> Self -> Summon 2
    // - Backline Caster's AllyDeath -> Killer -> MagicMissile 2 -> Plague 1
    // - Backline Protector's AllyDeath -> FallenAlly -> Rebirth 2
    // - Opposing EnemyWatcher's EnemyDeath -> FrontAlly -> Shield 3
    // Simultaneous wave rule: EnemyWatcher's new Shield 3 does NOT retroactively block Caster's Wave 0 missile!
    let front = custom_unit(
        "Martyr",
        2,
        2,
        ConditionTrigger::Death,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 2)],
    );
    let caster = custom_unit(
        "Caster",
        4,
        1,
        ConditionTrigger::AllyDeath,
        ConditionTarget::Killer,
        &[(AbilityColor::MagicMissile, 2), (AbilityColor::Plague, 1)],
    );
    let protector = custom_unit(
        "Protector",
        2,
        3,
        ConditionTrigger::AllyDeath,
        ConditionTarget::FallenAlly,
        &[(AbilityColor::Rebirth, 2)],
    );
    let killer = custom_unit(
        "Killer",
        2,
        4,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[],
    );
    let enemy_watcher = custom_unit(
        "Watcher",
        1,
        5,
        ConditionTrigger::EnemyDeath,
        ConditionTarget::FrontAlly,
        &[(AbilityColor::Shield, 3)],
    );

    let left = vec![front, caster, protector];
    let right = vec![killer, enemy_watcher];
    let log = simulate_chains(&[left.clone(), right.clone()], 42);

    let r0 = &log.rounds[0];
    let w0_events = &r0.waves[0].events;
    assert!(w0_events.iter().any(|e| e.ability == AbilityColor::Summon));
    assert!(w0_events.iter().any(|e| e.ability == AbilityColor::MagicMissile && e.lethal_contact));
    assert!(w0_events.iter().any(|e| e.ability == AbilityColor::Plague && e.lethal_contact));
    assert!(w0_events.iter().any(|e| matches!(e.continuation, Some(ContinuationKind::RebirthReturned { hp: 2 }))));
    assert!(w0_events.iter().any(|e| e.raised_skeleton == Some(Slot(0, 4))));
    assert!(r0.waves[0].after.get(Slot(0, 0)).unwrap().alive, "Martyr returned at 2 HP via Rebirth");
    assert!(!r0.waves[0].after.get(Slot(1, 0)).unwrap().alive, "Killer died to simultaneous MM 2 -> Plague 1");

    // Exact seat-swap symmetry for this 4-reaction simultaneous death wave!
    assert_seat_swap_symmetric(left, right, [101, 202], "one_death_many_simultaneous_events");
}

#[test]
fn fielded_upgrade_active_while_fielded_gone_on_death_and_restored_on_rebirth() {
    let mut donor = custom_unit(
        "Donor",
        1,
        2,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Plague, 1)],
    );
    donor.upgrades.push(TeamUpgrade {
        id: "plague_bonus".into(),
        ability: AbilityColor::Plague,
        title: "Virulent".into(),
        description: "+1 Plague".into(),
        bonus_strength: 1,
    });
    let partner = custom_unit(
        "Partner",
        1,
        5,
        ConditionTrigger::AllyDeath,
        ConditionTarget::FrontEnemy,
        &[(AbilityColor::Plague, 1)],
    );
    let enemy = custom_unit("Enemy", 2, 10, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);

    // 1. Donor dies in Round 0 strike -> Partner reacts in Wave 0 when Donor is dead -> NO upgrade (+0)!
    let log_dead = simulate_chains(&[vec![donor.clone(), partner.clone()], vec![enemy.clone()]], 7);
    let partner_plague = log_dead
        .causal_trace
        .iter()
        .find(|e| e.round == 0 && e.owner == Slot(0, 1) && e.ability == AbilityColor::Plague)
        .expect("Partner casts Plague on Donor death");
    assert_eq!(
        partner_plague.strength, 1,
        "dead donor must NOT grant fielded upgrade"
    );

    // 2. Protector revives Donor in Wave 0 -> in Round 1 Donor is alive again -> Partner gets +1 upgrade!
    let protector = custom_unit(
        "Protector",
        1,
        4,
        ConditionTrigger::AllyDeath,
        ConditionTarget::FallenAlly,
        &[(AbilityColor::Rebirth, 3)],
    );
    let log_reborn = simulate_chains(
        &[vec![donor, protector, partner], vec![enemy]],
        7,
    );
    let r1_donor_plague = log_reborn
        .causal_trace
        .iter()
        .find(|e| e.round == 1 && e.owner == Slot(0, 0) && e.ability == AbilityColor::Plague)
        .expect("Reborn Donor casts boosted Plague in Round 1");
    assert_eq!(
        r1_donor_plague.strength, 2,
        "reborn fielded donor must grant +1 Plague upgrade again"
    );
}

#[test]
fn seat_swap_symmetry_across_all_ten_abilities_and_simultaneous_waves() {
    let roster = walk_fixture_roster();
    // 1. Every single hero in the fixture roster (covering all 10 abilities) in asymmetric pairings.
    for (i, h_a) in roster.heroes.iter().enumerate() {
        let h_b = &roster.heroes[(i * 3 + 5) % roster.heroes.len()];
        let h_c = &roster.heroes[(i * 7 + 2) % roster.heroes.len()];
        let left = vec![ChainUnit::from_hero(h_a), ChainUnit::from_hero(h_b)];
        let right = vec![ChainUnit::from_hero(h_c), ChainUnit::from_hero(h_a)];
        assert_seat_swap_symmetric(
            left,
            right,
            [100 + i as u32, 500 + i as u32],
            &format!("roster_symmetry_{}_{}", h_a.name, h_c.name),
        );
    }

    // 2. Simultaneous mirror collisions that break sequential engines:
    //    - Victim vs Victim (simultaneous BoneCannon)
    //    - Shield vs MagicMissile (simultaneous wave Shield must not block Wave 0 damage asymmetrically)
    //    - Mutual Feast vs Feast (simultaneous HP steal on strike)
    //    - Vixen Ricochet -> Plague vs Vixen Ricochet -> Plague
    let victim_mirror = custom_unit(
        "Victim",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::BoneCannon, 2), (AbilityColor::Rebirth, 2)],
    );
    let filler = custom_unit("Filler", 1, 5, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    assert_seat_swap_symmetric(
        vec![victim_mirror.clone(), filler.clone(), filler.clone()],
        vec![victim_mirror, filler.clone(), filler],
        [77, 77],
        "simultaneous_bone_cannon_mirror",
    );

    let sh_mm = custom_unit(
        "ShMM",
        1,
        4,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Shield, 3)],
    );
    let mm_only = custom_unit(
        "MMOnly",
        1,
        4,
        ConditionTrigger::AfterStrike,
        ConditionTarget::Opponent,
        &[(AbilityColor::MagicMissile, 3)],
    );
    assert_seat_swap_symmetric(
        vec![sh_mm, mm_only.clone()],
        vec![mm_only, custom_unit("ShMM", 1, 4, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[(AbilityColor::Shield, 3)])],
        [31, 97],
        "simultaneous_shield_vs_missile",
    );

    let feast_setup = custom_unit(
        "Feaster",
        1,
        4,
        ConditionTrigger::AfterStrike,
        ConditionTarget::Opponent,
        &[(AbilityColor::Feast, 2), (AbilityColor::MagicMissile, 1)],
    );
    assert_seat_swap_symmetric(
        vec![feast_setup.clone()],
        vec![feast_setup],
        [55, 55],
        "simultaneous_mutual_feast",
    );
}

#[test]
fn causal_repeat_protection_bounded_reactions_and_fatigue_loop_termination() {
    // 1. Mutual DamageReceived -> Attacker -> MagicMissile 1 loop terminates cleanly via causal repeat protection.
    let ping = custom_unit(
        "Ping",
        1,
        20,
        ConditionTrigger::DamageReceived,
        ConditionTarget::Attacker,
        &[(AbilityColor::MagicMissile, 1)],
    );
    let log_ping = simulate_chains(&[vec![ping.clone()], vec![ping]], 1);
    assert_ne!(log_ping.outcome, ResultKind::Stalled);
    assert_eq!(log_ping.outcome, ResultKind::Draw);
    assert!(
        log_ping.rounds[0].waves.len() <= 3,
        "A<->B DamageReceived loop must terminate in <= 3 waves per round, got {}",
        log_ping.rounds[0].waves.len()
    );

    // 2. Mutual AllySummon -> Self -> Summon 1 pair on the same side stops cleanly via causal repeat protection.
    let trigger_summon = custom_unit(
        "Starter",
        1,
        5,
        ConditionTrigger::AfterStrike,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 1)],
    );
    let echo_a = custom_unit(
        "EchoA",
        1,
        5,
        ConditionTrigger::AllySummon,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 1)],
    );
    let echo_b = custom_unit(
        "EchoB",
        1,
        5,
        ConditionTrigger::AllySummon,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 1)],
    );
    let dummy = custom_unit("Dummy", 1, 10, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let log_sum = simulate_chains(&[vec![trigger_summon, echo_a, echo_b], vec![dummy.clone()]], 2);
    assert_ne!(log_sum.outcome, ResultKind::Stalled);
    assert!(
        log_sum.rounds[0].waves.len() <= 4,
        "EchoA <-> EchoB AllySummon loop must stop cleanly, got {} waves",
        log_sum.rounds[0].waves.len()
    );

    // 3. Self-killing Summon -> BoneCannon on AllyDeath cannot loop off its own sacrificed summon!
    let sac_loop = custom_unit(
        "SacLoop",
        1,
        5,
        ConditionTrigger::AllyDeath,
        ConditionTarget::SelfUnit,
        &[(AbilityColor::Summon, 2), (AbilityColor::BoneCannon, 1)],
    );
    let die_front = custom_unit("DieFront", 1, 1, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let tank = custom_unit("Tank", 1, 20, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let log_sac = simulate_chains(&[vec![die_front, sac_loop], vec![tank]], 3);
    assert_ne!(log_sac.outcome, ResultKind::Stalled);
    let r0_summons = log_sac
        .causal_trace
        .iter()
        .filter(|e| e.round == 0 && e.ability == AbilityColor::Summon)
        .count();
    assert_eq!(
        r0_summons, 1,
        "AllyDeath -> Summon -> BoneCannon must not re-trigger off its own sacrificed summon"
    );

    // 4. Turn 21+ quadratic Fatigue resolves 0-power standoffs deterministically and triggers death reactions!
    let wall_a = custom_unit("WallA", 0, 6, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let wall_b = custom_unit("WallB", 0, 2, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let log_fat = simulate_chains(&[vec![wall_a.clone()], vec![wall_b.clone()]], 1);
    assert_eq!(log_fat.outcome, ResultKind::Win);
    assert_eq!(
        log_fat.rounds.len(),
        FATIGUE_START + 2,
        "Turn 21 deals 1 (5 vs 1), Turn 22 deals 4 (1 vs 0 -> Win)"
    );
    assert_seat_swap_symmetric(vec![wall_a], vec![wall_b], [4, 9], "fatigue_asymmetric");

    let wall_eq = custom_unit("WallEq", 0, 5, ConditionTrigger::AfterStrike, ConditionTarget::SelfUnit, &[]);
    let log_fat_draw = simulate_chains(&[vec![wall_eq.clone()], vec![wall_eq]], 1);
    assert_eq!(log_fat_draw.outcome, ResultKind::Draw);
    assert_eq!(log_fat_draw.rounds.len(), FATIGUE_START + 2);
}

#[test]
fn all_ten_abilities_chain_timelines_pass_choreography_and_seek_invariants() {
    use crate::{
        chains::{CHAIN_PRESETS, simulate_and_check_preset},
        timeline::{CurveStyle, Ease, TextKind},
    };
    let cfg = BattleConfig::default();
    let strike_modes = [
        StrikeSpec::default(),
        StrikeSpec {
            anticipation: 0.0,
            lunge: 0.20,
            lunge_ease: Ease::QuartOut,
            advance: 0.20,
            advance_ease: Ease::QuartOut,
            ..StrikeSpec::default()
        },
    ];

    let mut saw_abilities = std::collections::HashSet::new();
    let mut saw_handoff = false;
    let mut saw_absorbed_text = false;
    let mut saw_skeleton = false;
    let mut saw_revived = false;
    let mut saw_swap = false;

    for preset in CHAIN_PRESETS {
        for spec in strike_modes {
            let (log, tl, report) = simulate_and_check_preset(preset.slug, spec, cfg)
                .unwrap_or_else(|errs| panic!("{} failed invariants: {errs:#?}", preset.slug));
            assert!(tl.total > 0.0, "{} must have positive duration", preset.slug);
            assert_eq!(tl.causal_event_times.len(), log.causal_trace.len());
            for ev in &log.causal_trace {
                saw_abilities.insert(ev.ability);
            }
            if tl.curves.iter().any(|c| c.style == CurveStyle::ChainHandoff) {
                saw_handoff = true;
            }
            if tl
                .texts
                .iter()
                .any(|t| matches!(t.kind, TextKind::Absorbed { .. }))
            {
                saw_absorbed_text = true;
            }
            if report.skeleton_summoned {
                saw_skeleton = true;
            }
            if tl.texts.iter().any(|t| {
                matches!(&t.kind, TextKind::ChainLink { badge: Some(b), .. } if b == "REVIVED")
            }) {
                saw_revived = true;
            }
            if tl.texts.iter().any(|t| {
                matches!(&t.kind, TextKind::ChainLink { badge: Some(b), .. } if b == "SWAP")
            }) {
                saw_swap = true;
            }
        }
    }

    assert_eq!(
        saw_abilities.len(),
        AbilityColor::ALL.len(),
        "Showcase presets must cover all 10 abilities; covered: {saw_abilities:?}"
    );
    assert!(saw_handoff, "expected causal ChainHandoff curves");
    assert!(saw_absorbed_text, "expected explicit Absorbed shield badges");
    assert!(saw_skeleton, "expected Plague lethal Skeleton raise");
    assert!(saw_revived, "expected Rebirth REVIVED return badge");
    assert!(saw_swap, "expected Swap SWAP exchange badge");
}

#[test]
fn legal_bot_run_tower_seed_10_floors_no_ghosts_and_json_roundtrip() {
    let roster = walk_fixture_roster();
    let seed = ChainTowerSeed::default_bot_seeded_10(roster);
    assert_eq!(seed.floors.len(), 10);
    seed.validate().expect("default 10-floor seed must validate");

    // Floors 1-2 must be climb-only (no boss) with legal non-Ghost challengers.
    for f in &seed.floors[..2] {
        assert!(f.boss.is_none(), "floor {} must not have a boss", f.floor);
        assert!(
            !f.challengers.is_empty(),
            "floor {} must have legal bot challengers",
            f.floor
        );
    }
    // Floors 3-10 must have both legal bosses and legal challengers.
    for f in &seed.floors[2..] {
        assert!(f.boss.is_some(), "floor {} must have a boss", f.floor);
        assert!(
            !f.challengers.is_empty(),
            "floor {} must have legal challengers",
            f.floor
        );
    }
    // Zero Ghosts anywhere in bot names or unit bases.
    for f in &seed.floors {
        if let Some(ref b) = f.boss {
            assert!(!b.bot_name.to_lowercase().contains("ghost"));
            validate_chain_team(&b.team, "seed boss").unwrap();
        }
        for c in &f.challengers {
            assert!(!c.bot_name.to_lowercase().contains("ghost"));
            validate_chain_team(&c.team, "seed challenger").unwrap();
        }
    }

    // JSON round-trip and ChainTower::from_seed.
    let json = seed.to_json().expect("serialize seed");
    let parsed = ChainTowerSeed::from_json(&json).expect("deserialize seed");
    assert_eq!(parsed, seed);
    let tower = ChainTower::from_seed(&parsed).expect("build tower from seed");
    assert_eq!(tower.height(), 10);
    assert!(!tower.has_boss(1));
    assert!(!tower.has_boss(2));
    assert!(tower.has_boss(3));
    assert!(tower.has_boss(10));

    // Reject Ghost bases or floor 1 boss in tampered seeds.
    let mut ghost_seed = seed.clone();
    ghost_seed.floors[0].challengers[0].team[0].bases = vec!["Ghost".into()];
    assert!(ghost_seed.validate().is_err(), "Ghost unit must be rejected");

    let mut early_boss_seed = seed;
    early_boss_seed.floors[1].boss = Some(early_boss_seed.floors[1].challengers[0].clone());
    assert!(
        early_boss_seed.validate().is_err(),
        "Floor 2 boss must be rejected"
    );
}
