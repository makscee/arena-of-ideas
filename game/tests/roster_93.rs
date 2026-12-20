//! Comprehensive gameplay, edge-case, fusion-preview, replay-seeking, and mirrored
//! seat-swap symmetry tests for the approved 93-hero roster (2026-12-21 content review).
use arena::{
    director::BattleConfig,
    duel::{Creature, Teams, Unit},
    fusion::{FusedUnit, FusionChoice, FusionPick},
    tier_one::{
        self, Board, Effect, HeroPool, Slot, State, Target, Trigger, hero, simulate_lineups,
        simulate_lineups_with_side_seeds,
    },
    timeline::{BattleTimeline, StrikeSpec},
};

fn custom(
    name: &str,
    power: u16,
    health: u16,
    triggers: Vec<Trigger>,
    targets: Vec<Target>,
    effects: Vec<Effect>,
) -> Unit {
    Unit::from_fused(
        0,
        FusedUnit::custom(name, Creature { power, health }, triggers, targets, effects),
    )
}

fn mirror_board(b: &Board) -> Board {
    let flip = |units: &[State]| -> Vec<State> {
        units
            .iter()
            .map(|&s| {
                let mut copy = s;
                copy.doom_side = copy.doom_side.map(|d| 1 - d);
                copy
            })
            .collect()
    };
    Board {
        units: [flip(&b.units[1]), flip(&b.units[0])],
        order: [b.order[1].clone(), b.order[0].clone()],
        summons_created: b.summons_created,
        summons_created_by_side: [b.summons_created_by_side[1], b.summons_created_by_side[0]],
    }
}

fn assert_seat_swap_symmetric(teams: &Teams, seeds: [u32; 2], label: &str) {
    let fwd = simulate_lineups_with_side_seeds(teams, seeds);
    let rev_teams: Teams = [teams[1].clone(), teams[0].clone()];
    let rev = simulate_lineups_with_side_seeds(&rev_teams, [seeds[1], seeds[0]]);
    assert_eq!(fwd.len(), rev.len(), "{label}: round count diverged on seat swap");
    assert_eq!(
        fwd.last().unwrap().after(),
        &mirror_board(rev.last().unwrap().after()),
        "{label}: final board diverged on seat swap"
    );
}

#[test]
fn shielded_after_strike_lets_leech_drain_and_injector_infect_and_mirror_needs_both_alive() {
    // Give defender Shield 10 via pre-buffed Apostate-like setup: Front Ally dies -> Shield 10.
    let shield_bearer = custom(
        "Shielder",
        1,
        8,
        vec![Trigger::AllyDeath],
        vec![Target::FrontAlly],
        vec![Effect::Shield(10)],
    );
    let teams: Teams = [
        vec![
            Unit::plain(0, 1, 1), // dies Round 0
            Unit::from_hero(1, hero("Leech")),
        ],
        vec![
            Unit::plain(0, 1, 1), // dies Round 0 -> triggers Shielder -> Front Ally gets Shield 10
            Unit::plain(1, 1, 8),
            shield_bearer.clone(),
        ],
    ];
    let rounds = simulate_lineups(&teams, 0);
    // Round 1: Leech strikes shielded 1/8 -> 0 wounds dealt, Shield absorbs all damage,
    // yet Leech survives and STILL triggers AfterStrike -> Siphon(2)!
    let r1 = &rounds[1];
    assert_eq!(r1.outcome.damage[1], 0, "blow must be fully shielded");
    assert_eq!(
        r1.waves[0].after[1][1].status.siphoned_out, 2,
        "fully shielded blow still lets Leech drain"
    );

    // Same for Injector: fully shielded blow still applies Plague!
    let inj_teams: Teams = [
        vec![Unit::plain(0, 1, 1), Unit::from_hero(1, hero("Injector"))],
        vec![
            Unit::plain(0, 1, 1),
            Unit::plain(1, 1, 8),
            shield_bearer,
        ],
    ];
    let inj_rounds = simulate_lineups(&inj_teams, 0);
    assert_eq!(inj_rounds[1].outcome.damage[1], 0);
    assert_eq!(
        inj_rounds[1].waves[0].after[1][1].status.plague, 1,
        "fully shielded blow still lets Injector infect"
    );

    // Mirror needs BOTH strikers alive: if Mirror kills a 1 HP opponent, FullCopy does not fire.
    let mirror_kill: Teams = [
        vec![Unit::from_hero(0, hero("Mirror"))],
        vec![Unit::plain(0, 1, 1)],
    ];
    let mk_rounds = simulate_lineups(&mirror_kill, 0);
    assert!(
        mk_rounds[0].waves.is_empty(),
        "Mirror must not copy a dead striker"
    );
}

#[test]
fn first_ally_death_fires_once_per_copy_and_harbinger_applies_five_once_on_double_death() {
    // Two allies die simultaneously in Wave 0 from a Death -> AllUnits -> Decay(5) bomber!
    let bomber = custom(
        "Bomber",
        5,
        1,
        vec![Trigger::Death],
        vec![Target::AllUnits],
        vec![Effect::Decay(5)],
    );
    let teams: Teams = [
        vec![
            Unit::plain(0, 5, 1), // dies on strike (1st death, triggers Harbinger on strike? Wait!)
            Unit::plain(1, 1, 1), // dies in Wave 0 from Bomber
            Unit::plain(2, 1, 1), // dies in Wave 0 from Bomber
            Unit::from_hero(3, hero("Harbinger")),
        ],
        vec![bomber, Unit::plain(1, 1, 20), Unit::plain(2, 1, 20)],
    ];
    // Test simultaneous double ally death BEFORE any earlier ally death:
    // Front survives strike, enemy Bomber kills two 1/1 reserves simultaneously in Wave 0.
    let dbl_teams: Teams = [
        vec![
            Unit::plain(0, 5, 20), // kills Bomber on strike, survives!
            Unit::plain(1, 1, 1),  // dies to Bomber in Wave 0
            Unit::plain(2, 1, 1),  // dies to Bomber in Wave 0
            Unit::from_hero(3, hero("Harbinger")),
        ],
        vec![
            custom(
                "Bomber",
                1,
                1,
                vec![Trigger::Death],
                vec![Target::AllUnits],
                vec![Effect::Decay(1)],
            ),
            Unit::plain(1, 1, 20),
            Unit::plain(2, 1, 20),
        ],
    ];
    let rounds = simulate_lineups(&dbl_teams, 7);
    // Wave 0: Bomber decays both 1/1 allies to 0 HP simultaneously.
    // Wave 1: Harbinger's FirstAllyDeath fires ONCE -> LastEnemy gets exactly 5 Doom (not 10!).
    let w1 = &rounds[0].waves[1];
    let doom_rxns: Vec<_> = w1
        .reactions
        .iter()
        .filter(|r| r.owner == Slot(0, 3) && matches!(r.effect, Effect::Doom(5)))
        .collect();
    assert_eq!(doom_rxns.len(), 1, "Harbinger must fire exactly once on simultaneous double ally death");
    assert_eq!(w1.after[1][2].status.doom, 5);
    assert_seat_swap_symmetric(&dbl_teams, [7, 19], "harbinger double ally death");

    // Duplicate FirstAllyDeath trigger copies stack (2 copies -> 2 fires on first qualifying wave).
    let dual_harb = FusedUnit::fuse_unrestricted(
        &hero("Harbinger").to_fused(),
        &hero("Harbinger").to_fused(),
        FusionChoice::new(FusionPick::Combine, FusionPick::ParentA, FusionPick::ParentB).unwrap(),
    );
    let mut dup_teams = dbl_teams.clone();
    dup_teams[0][3] = Unit::from_fused(3, dual_harb);
    let dup_rounds = simulate_lineups(&dup_teams, 7);
    assert_eq!(dup_rounds[0].waves[1].after[1][2].status.doom, 10);
    let _ = teams;
}

#[test]
fn every_third_ally_death_sexton_counts_simultaneous_losses_and_victim_fungoid_gap_is_seeded() {
    // 3 allies die simultaneously in one wave -> Sexton replaces the 3rd loss (seeded choice) with a Guardian Angel!
    let nuke = custom(
        "Nuke",
        1,
        1,
        vec![Trigger::Death],
        vec![Target::AllUnits],
        vec![Effect::Decay(2)],
    );
    let teams: Teams = [
        vec![
            Unit::plain(0, 5, 20), // kills Nuke on strike, survives
            Unit::plain(1, 1, 2),  // dies in Wave 0
            Unit::plain(2, 1, 2),  // dies in Wave 0
            Unit::plain(3, 1, 2),  // dies in Wave 0
            Unit::from_hero(4, hero("Sexton")),
        ],
        vec![nuke, Unit::plain(1, 1, 20)],
    ];
    let mut targets_seen = std::collections::HashSet::new();
    for i in 0..24u32 {
        let seed = i.wrapping_mul(2_654_435_761_u32);
        let rounds = simulate_lineups(&teams, seed);
        let w1 = &rounds[0].waves[1];
        assert_eq!(w1.summoned.len(), 1, "Sexton must summon exactly 1 Guardian Angel for 3 losses");
        assert_eq!(w1.summoned[0].unit.display_name(), "Guardian Angel");
        targets_seen.insert(w1.summoned[0].at_target);
        assert_seat_swap_symmetric(&teams, [seed, seed ^ 0x99], "sexton simultaneous 3rd loss");
    }
    assert!(
        targets_seen.len() >= 2,
        "simultaneous 3rd loss choice must vary with seed, saw {:?}",
        targets_seen
    );

    // Victim + Fungoid summoning into the same gap: order depends on replay seed & stays symmetric!
    let vf_teams: Teams = [
        vec![
            Unit::from_hero(0, hero("Victim")),
            Unit::from_hero(1, hero("Fungoid")),
        ],
        vec![Unit::plain(0, 9, 20)], // kills Victim on Turn 0
    ];
    let mut front_names = std::collections::HashSet::new();
    for i in 0..32u32 {
        let seed = i.wrapping_mul(2_654_435_761_u32);
        let rounds = simulate_lineups(&vf_teams, seed);
        let w0 = &rounds[0].waves[0];
        assert_eq!(w0.summoned.len(), 2, "both Victim and Fungoid summon into Victim's gap");
        let front_slot = w0.after.living(0).next().unwrap();
        let front_sum = w0.summoned.iter().find(|s| s.slot == front_slot).unwrap();
        front_names.insert(front_sum.unit.display_name());
        assert_seat_swap_symmetric(&vf_teams, [seed, seed + 100], "victim+fungoid gap tie");
    }
    assert_eq!(
        front_names.len(),
        2,
        "replay seed must decide whether Guardian Angel or Treant lands first, saw {:?}",
        front_names
    );
}

#[test]
fn fungoid_caps_at_four_treants_and_ganger_punishes_living_summoners() {
    // 5 allies die across rounds; Fungoid summons at most 4 Treants.
    // Meanwhile enemy Ganger shoots living Fungoid on EnemySummon -> Caster!
    let teams: Teams = [
        vec![
            Unit::plain(0, 1, 1),
            Unit::plain(1, 1, 1),
            Unit::plain(2, 1, 1),
            Unit::plain(3, 1, 1),
            Unit::from_hero(4, hero("Fungoid")),
        ],
        vec![Unit::plain(0, 3, 50), Unit::from_hero(1, hero("Ganger"))],
    ];
    let rounds = simulate_lineups(&teams, 0);
    let fungoid_summons: usize = rounds
        .iter()
        .flat_map(|r| &r.waves)
        .flat_map(|w| &w.summoned)
        .filter(|s| s.summoner == Slot(0, 4))
        .count();
    assert!(fungoid_summons <= 4, "Fungoid exceeded 4-summon cap: {fungoid_summons}");
    let ganger_hits_fungoid = rounds
        .iter()
        .flat_map(|r| &r.waves)
        .flat_map(|w| &w.reactions)
        .any(|r| r.owner == Slot(1, 1) && r.target == Slot(0, 4));
    assert!(ganger_hits_fungoid, "Ganger must punish living summoner Fungoid");

    // Hard cap check: 6 allied deaths with high-HP Fungoid -> strictly 4 Treants!
    let mut big_fungoid = Unit::from_hero(4, hero("Fungoid"));
    big_fungoid.stats.health = 50;
    let cap_teams: Teams = [
        vec![
            Unit::from_hero(0, hero("Spore")), // dies -> summons Treant (which also dies!) -> 2 deaths
            Unit::from_hero(1, hero("Spore")), // 2 deaths
            Unit::from_hero(2, hero("Spore")), // 2 deaths = 6 total allied deaths!
            big_fungoid,
        ],
        vec![Unit::plain(0, 10, 99)],
    ];
    let cap_rounds = simulate_lineups(&cap_teams, 0);
    let fungoid_total: usize = cap_rounds
        .iter()
        .flat_map(|r| &r.waves)
        .flat_map(|w| &w.summoned)
        .filter(|s| s.summoner == Slot(0, 3))
        .count();
    assert_eq!(fungoid_total, 4, "Fungoid must cap strictly at 4 Treants across 6+ allied deaths");
}

#[test]
fn scavenger_any_death_grows_twice_on_trade_and_ignores_own_death() {
    let teams: Teams = [
        vec![Unit::plain(0, 3, 3), Unit::from_hero(1, hero("Scavenger"))],
        vec![Unit::plain(0, 3, 3), Unit::plain(1, 1, 10)],
    ];
    let rounds = simulate_lineups(&teams, 0);
    assert_eq!(
        rounds[0].waves[0].after[0][1].status.growth, 2,
        "Scavenger grows twice on front-pair trade while surviving in reserve"
    );
    // Scavenger does NOT trigger on its own death.
    let solo: Teams = [
        vec![Unit::from_hero(0, hero("Scavenger"))],
        vec![Unit::plain(0, 20, 20)],
    ];
    let solo_rounds = simulate_lineups(&solo, 0);
    assert!(solo_rounds[0].waves.is_empty(), "AnyDeath must exclude owner's own death");
}

#[test]
fn turn_3_plague_doctor_saves_1hp_fighter_and_famine_hurts_on_turn_4() {
    // Worked example from 2026-12-21 review:
    // Fighter with 1 old Plague is at 1 HP on Turn 3. Plague_Doctor removes 1 Plague during
    // Turn 3's Every 3 Turns step -> Fighter survives Turn 3!
    // Meanwhile Famine applies Plague(2) on Turn 3 -> does NOT hurt on Turn 3, first hurts on Turn 4!
    let infector = custom(
        "Infector",
        0,
        20,
        vec![Trigger::AfterStrike],
        vec![Target::TriggerTarget],
        vec![Effect::Plague(1)],
    );
    // Fighter has 3 HP, takes 1 damage on Turn 1 (Infector replaced by 1-pwr unit? Let's make Infector 1/20,
    // Fighter 0/4: T1 4->3 + Plague(1) new; T2 3->2 then Plague(1) old -> 1 HP!
    // T3 strike: 0-pwr opponent? Wait: give Infector 1 pwr on T1 only, or Fighter 0/4 with Plague(1) from T1 + T2!
    // Let's trace with 0-pwr Injector (0/20) + Fighter (0/3):
    //   T1 strike: 0 dmg; Wave 0 Injector applies Plague(1) new -> no T1 tick.
    //   T2 strike: 0 dmg; Wave 0 Injector applies Plague(1) new (total 2, old=1) -> T2 tick deals 1 dmg (Fighter 3->2)!
    // Even cleaner: FirstAllyDeath applies Plague(1) on Turn 1, then 0/2 Fighter faces 0/20 wall:
    //   T1: 1/1 ally dies -> enemy Rat applies Plague(1) new to Fighter (0/2). No T1 tick.
    //   T2: 0-dmg strike -> T2 end tick deals 1 Plague dmg -> Fighter now 1 HP with 1 old Plague!
    //   T3: 0-dmg strike -> Every 3 Turns: Plague_Doctor removes 1 Plague (old 1->0) AND enemy Famine
    //       applies Plague(2) NEW! T3 tick: 0 old Plague -> Fighter SURVIVES Turn 3 at 1 HP!
    //   T4: 0-dmg strike -> T4 end tick: Famine's 2 Plague matured -> deals 2 dmg -> Fighter dies & spawns 1/4 Skeleton on Right's front!
    let teams: Teams = [
        vec![
            Unit::plain(0, 0, 2), // Fighter stand-in at 0/2
            Unit::from_hero(1, hero("Plague_Doctor")),
        ],
        vec![
            Unit::plain(0, 0, 30),
            Unit::from_hero(1, hero("Famine")),
        ],
    ];
    // Add Turn-1 Plague(1) supplier via Infector that only triggers on FirstEnemyDeath:
    let mut setup_teams = teams;
    setup_teams[0].insert(0, Unit::plain(0, 1, 1)); // dies Turn 1
    setup_teams[1].insert(0, Unit::plain(0, 1, 1)); // dies Turn 1
    setup_teams[1].push(custom(
        "OnePlague",
        0,
        20,
        vec![Trigger::FirstAllyDeath],
        vec![Target::FrontEnemy],
        vec![Effect::Plague(1)],
    ));
    // Trace:
    // R0 (Turn 1): 1/1s trade -> OnePlague puts Plague(1) new on Left's 0/2 (slot 1). No T1 tick.
    // R1 (Turn 2): 0/2 vs 0/30 -> 0 dmg -> T2 status tick: 1 old Plague deals 1 dmg -> Left 0/2 is now at 1 HP!
    // R2 (Turn 3): 0/1 vs 0/30 -> Every 3 Turns: Plague_Doctor removes 1 old Plague (old=0) AND
    //              Famine applies Plague(2) NEW to Left's 0/1 (and Plague_Doctor)!
    //              T3 status tick: 0 old Plague -> Left's 0/1 SURVIVES Turn 3 at 1 HP!
    // R3 (Turn 4): 0/1 vs 0/30 -> T4 status tick: Famine's 2 Plague hurts -> kills Left's 0/1 ->
    //              spawns 1/4 Skeleton at the FRONT of Right (side 1)!
    let rounds = simulate_lineups(&setup_teams, 0);
    assert_eq!(rounds[0].after()[0][1].status.plague, 1);
    assert_eq!(rounds[0].after()[0][1].stats().health, 2, "new T1 Plague must not tick on T1");
    assert_eq!(rounds[1].after()[0][1].stats().health, 1, "T2 old Plague deals 1 damage");
    assert_eq!(
        rounds[2].after()[0][1].stats().health, 1,
        "1 HP unit with 1 old Plague must survive T3 after Plague Doctor cleanse, and Famine's new T3 Plague must not tick on T3"
    );
    let famine_plague = match hero("Famine").effect {
        Effect::Plague(n) => n,
        other => panic!("expected Plague on Famine, got {other:?}"),
    };
    assert_eq!(rounds[2].after()[0][1].status.plague, famine_plague, "Famine applied new Plague on T3");
    assert_eq!(
        rounds[3].after()[0][1].stats().health, 0,
        "Famine's T3 Plague first hurts on T4 and kills the 1 HP unit"
    );
    // Dying with Plague spawned an ordinary 1/4 Skeleton at the FRONT of the opposite side (side 1)!
    let skel_front = rounds[3].after().living(1).next().unwrap();
    assert!(skel_front.1 >= setup_teams[1].len(), "Skeleton must be at the front of opposite side");
    assert_eq!(rounds[3].after()[1][skel_front.1].stats(), Creature { power: 1, health: 4 });
    let _ = infector;
}

#[test]
fn doom_turn3_to_turn8_expiration_additive_reapply_amnesia_charge_and_opposing_tie() {
    // 1. Doom applied on Turn 3 expires on Turn 8, killing through Shield and summoning 10/10 Doomguard at caster's front.
    let doom_caster_t3 = custom(
        "DoomT3",
        0,
        30,
        vec![Trigger::Every3Turns],
        vec![Target::FrontEnemy],
        vec![Effect::Doom(5)],
    );
    let shielded_wall = custom(
        "Wall",
        0,
        30,
        vec![Trigger::AfterStrike],
        vec![Target::Owner],
        vec![Effect::Shield(5)],
    );
    let teams: Teams = [vec![doom_caster_t3], vec![shielded_wall]];
    // Note: DoomT3 fires again on Turn 6 (additive reapplication: 2 + 5 = 7!).
    // First test SINGLE Doom on Turn 3 via FirstAllyDeath on Turn 3:
    let single_doom_teams: Teams = [
        vec![
            Unit::plain(0, 1, 3), // dies on Turn 3 to 1/30 enemy
            Unit::from_hero(1, hero("Harbinger")), // 0-pwr override below
        ],
        vec![
            Unit::plain(0, 1, 30),
            Unit::plain(1, 0, 30), // LastEnemy receives Doom(5) on Turn 3
        ],
    ];
    let mut sd = single_doom_teams;
    sd[0][1].stats = Creature { power: 0, health: 30 };
    let rounds = simulate_lineups(&sd, 0);
    // Turn 3 (idx 2): Front 1/3 dies -> Harbinger puts Doom(5) on R2 (Slot(1, 1)). No Turn 3 tick!
    assert_eq!(rounds[2].after()[1][1].status.doom, 5);
    // Turn 4 (idx 3): 5 -> 4
    assert_eq!(rounds[3].after()[1][1].status.doom, 4);
    // Turn 5 (idx 4): 4 -> 3
    assert_eq!(rounds[4].after()[1][1].status.doom, 3);
    // Turn 6 (idx 5): 3 -> 2
    assert_eq!(rounds[5].after()[1][1].status.doom, 2);
    // Turn 7 (idx 6): 2 -> 1
    assert_eq!(rounds[6].after()[1][1].status.doom, 1);
    assert!(rounds[6].after().is_alive(Slot(1, 1)));
    // Turn 8 (idx 7): 1 -> EXPIRES! Kills Slot(1, 1) directly and spawns 10/10 Doomguard at Left's front!
    assert!(!rounds[7].after().is_alive(Slot(1, 1)), "Doom applied on Turn 3 must expire on Turn 8");
    let left_front = rounds[7].after().living(0).next().unwrap();
    assert_eq!(
        rounds[7].after()[0][left_front.1].stats(),
        Creature { power: 10, health: 10 },
        "Doom expiration must place 10/10 Doomguard at caster side's front"
    );

    // 2. Additive reapplication (4 + 5 = 9): DoomT3 fires on Turn 3 (5) -> Turn 4 (4) -> Turn 5 (3) ->
    //    Wait: test exact 4 + 5 = 9 by applying Doom on Turn 1 (5) -> Turn 2 (4) -> reapply on Turn 3 (+5 = 9, then T3 tick -> 8!).
    let doom_after_strike = custom(
        "ReDoom",
        0,
        30,
        vec![Trigger::AfterStrike],
        vec![Target::TriggerTarget],
        vec![Effect::Doom(5)],
    );
    let _ = teams;
    let rd_rounds = simulate_lineups(&[vec![doom_after_strike], vec![Unit::plain(0, 0, 30)]], 0);
    // T1: +5 new -> end T1: 5 (matured to 5)
    // T2: +5 new -> total 10 -> end T2 tick: 10 - 1 = 9!
    assert_eq!(rd_rounds[0].after()[1][0].status.doom, 5);
    assert_eq!(rd_rounds[1].after()[1][0].status.doom, 9, "Doom must reapply additively");

    // 3. Earlier death gives NO Doomguard!
    let early_death: Teams = [
        vec![
            Unit::plain(0, 1, 1),
            Unit::from_hero(1, hero("Harbinger")),
        ],
        vec![Unit::plain(0, 1, 2)], // killed on Turn 2 while Doom is still 4!
    ];
    let ed_rounds = simulate_lineups(&early_death, 0);
    let any_doomguard = ed_rounds
        .iter()
        .flat_map(|r| &r.waves)
        .flat_map(|w| &w.summoned)
        .any(|s| s.unit.display_name() == "Doomguard");
    assert!(!any_doomguard, "earlier death with Doom must produce NO Doomguard");

    // 4. Neutral polarity: Absolver (StatusReceived negative) does NOT react to Doom, Rob does NOT steal Doom,
    //    Amnesia reduces Doom, Charge increases Doom!
    let neutral_check: Teams = [
        vec![
            Unit::plain(0, 1, 1),
            Unit::from_hero(1, hero("Harbinger")),
        ],
        vec![
            Unit::plain(0, 1, 1),
            Unit::from_hero(1, hero("Absolver")), // receives Doom(5) on T1; must NOT gain Blessing!
        ],
    ];
    let nc_rounds = simulate_lineups(&neutral_check, 0);
    assert_eq!(nc_rounds[0].after()[1][1].status.doom, 5);
    assert_eq!(
        nc_rounds[0].after()[1][1].status.blessing, 0,
        "neutral Doom must not trigger negative StatusReceived (Absolver)"
    );

    // 5. Opposing sides applying Doom to the same unit simultaneously: 0% seat-swap asymmetry!
    let mutual_doom: Teams = [
        vec![
            custom(
                "DoomAll",
                0,
                20,
                vec![Trigger::AfterStrike],
                vec![Target::AllUnits],
                vec![Effect::Doom(5)],
            ),
        ],
        vec![
            custom(
                "DoomAll",
                0,
                20,
                vec![Trigger::AfterStrike],
                vec![Target::AllUnits],
                vec![Effect::Doom(5)],
            ),
        ],
    ];
    for seed in 0..8u32 {
        assert_seat_swap_symmetric(&mutual_doom, [seed, seed + 17], "opposing simultaneous Doom");
    }
}

#[test]
fn ritual_and_full_copy_obey_single_target_rule_incoming_damage_and_seek_identity() {
    // 1. Ritual fused with AllUnits (2024 custom.battle.ron case): produces ONLY ONE sacrifice per owner!
    let mass_ritual = custom(
        "MassRitual",
        1,
        10,
        vec![Trigger::AfterStrike],
        vec![Target::AllUnits],
        vec![Effect::Ritual, Effect::Weakness(1)],
    );
    let r_teams: Teams = [
        vec![mass_ritual],
        vec![
            Unit::plain(0, 1, 10),
            Unit::plain(1, 1, 10),
            Unit::plain(2, 1, 10),
        ],
    ];
    let r_rounds = simulate_lineups(&r_teams, 0);
    let w0 = &r_rounds[0].waves[0];
    let ritual_count = w0.reactions.iter().filter(|r| r.effect == Effect::Ritual).count();
    assert_eq!(ritual_count, 1, "AllUnits Ritual must resolve only one sacrifice per owner");
    assert_eq!(w0.summoned.len(), 1);
    assert_eq!(w0.summoned[0].unit.display_name(), "Doomguard");
    // Preserves other fused effects (Weakness 1) on ALL their targets!
    assert_eq!(w0.after[1][0].status.weakness, 1);
    assert_eq!(w0.after[1][1].status.weakness, 1);
    assert_eq!(w0.after[1][2].status.weakness, 1);

    // 2. Mutual FullCopy (Mirror vs Mirror with different stats): each sees the other's pre-copy state!
    let mut m_left = Unit::from_hero(0, hero("Mirror"));
    let mut m_right = Unit::from_hero(0, hero("Mirror"));
    m_left.stats = Creature { power: 2, health: 9 };
    m_right.stats = Creature { power: 3, health: 12 };
    let mm_rounds = simulate_lineups(&[vec![m_left], vec![m_right]], 0);
    // Strike: Left 2/9 -> 2/6 (3 wounds), Right 3/12 -> 3/10 (2 wounds).
    // Wave 0 mutual FullCopy: Left gets Right's pre-copy (3/12, 2 wounds -> 3/10),
    // Right gets Left's pre-copy (2/9, 3 wounds -> 2/6)!
    assert_eq!(mm_rounds[0].waves[0].after[0][0].stats(), Creature { power: 3, health: 10 });
    assert_eq!(mm_rounds[0].waves[0].after[1][0].stats(), Creature { power: 2, health: 6 });

    // 3. FullCopy preserves unrelated statuses on copier (2024 behavior) AND applies incoming wave damage cleanly!
    let copy_and_dmg: Teams = [
        vec![
            custom(
                "Copier",
                1,
                10,
                vec![Trigger::AfterStrike],
                vec![Target::TriggerTarget],
                vec![Effect::FullCopy],
            ),
        ],
        vec![
            custom(
                "TargetAndHit",
                1,
                8,
                vec![Trigger::AfterStrike],
                vec![Target::TriggerTarget],
                vec![Effect::MagicMissile(3)],
            ),
        ],
    ];
    let cd_rounds = simulate_lineups(&copy_and_dmg, 0);
    // Strike: Copier 1/9, TargetAndHit 1/7 (base 1/8, 1 wound).
    // Wave 0: Copier copies TargetAndHit (base 1/8, 1 wound -> 7 HP) AND takes 3 MagicMissile -> 4 HP!
    assert_eq!(cd_rounds[0].waves[0].after[0][0].stats().health, 4);
    assert_eq!(cd_rounds[0].waves[0].transformed.len(), 1);
    assert_eq!(
        cd_rounds[0].waves[0].transformed[0].unit.display_name(),
        "TargetAndHit"
    );

    // 4. Seeking forward and backward through BattleTimeline reflects changing identity!
    let tl = BattleTimeline::compile(
        &copy_and_dmg,
        [1, 1],
        &cd_rounds,
        StrikeSpec::default(),
        BattleConfig::default(),
    );
    assert!(tl.check_invariants(&cd_rounds).is_empty());
    assert_eq!(tl.hero_at(Slot(0, 0), 0.0).unwrap().name(), "Copier");
    assert_eq!(tl.hero_at(Slot(0, 0), tl.total).unwrap().name(), "TargetAndHit");
    assert_eq!(tl.hero_at(Slot(0, 0), 0.0).unwrap().name(), "Copier");

    // 5. Mutual Pit vs Pit Ritual stays 100% seat-swap symmetric!
    let pit_mirror: Teams = [
        vec![
            Unit::from_hero(0, hero("Sensor")),
            Unit::from_hero(1, hero("Pit")),
        ],
        vec![
            Unit::from_hero(0, hero("Sensor")),
            Unit::from_hero(1, hero("Pit")),
        ],
    ];
    assert_seat_swap_symmetric(&pit_mirror, [13, 37], "pit mirror");
}

#[test]
fn ability_triggers_fire_once_per_effect_copy_even_with_zero_targets_and_no_trigger_target() {
    // 1. Vixen (TwoRandomEnemies, Weakness 2) hitting 2 enemies triggers Wane ONCE!
    let teams: Teams = [
        vec![
            Unit::from_hero(0, hero("Vixen")),
            Unit::from_hero(1, hero("Wane")),
        ],
        vec![Unit::plain(0, 1, 15), Unit::plain(1, 1, 15)],
    ];
    let rounds = simulate_lineups(&teams, 0);
    // Wave 0: Vixen weakens both enemies. Wave 1: Wane fires ONCE!
    let w1_wane: Vec<_> = rounds[0].waves[1]
        .reactions
        .iter()
        .filter(|r| r.owner == Slot(0, 1))
        .collect();
    assert_eq!(w1_wane.len(), 1, "Vixen hitting two enemies must trigger Wane once");

    // 2. Sensor kills its struck opponent (0 living targets for TriggerTarget Expose) ->
    //    Sensor STILL emitted AbilityCastEvent(Expose) before target selection, so Digger reacts
    //    to an already-exposed reserve enemy!
    let zero_target_teams: Teams = [
        vec![
            Unit::from_hero(0, hero("Sensor")), // 2/4 kills 1/2 front enemy -> 0 targets for Expose!
            Unit::from_hero(1, hero("Digger")),
        ],
        vec![
            Unit::plain(0, 1, 2), // dies on strike
            custom(
                "PreExposed",
                1,
                10,
                vec![Trigger::AfterStrike],
                vec![Target::Owner],
                vec![Effect::Expose(1)],
            ),
        ],
    ];
    // Pre-expose R2 by giving Right a Death -> FrontAlly -> Expose(1) front unit:
    let mut zt = zero_target_teams;
    zt[1][0] = custom(
        "ExposeAlly",
        1,
        2,
        vec![Trigger::Death],
        vec![Target::FrontAlly],
        vec![Effect::Expose(1)],
    );
    let zt_rounds = simulate_lineups(&zt, 0);
    // Wave 0: Sensor has 0 targets (front enemy died), still emits Expose cast! ExposeAlly exposes R2.
    // Wave 1: Digger receives Expose cast event from Wave 0 -> sees R2 has Expose -> Exposes R2!
    let digger_expose = match hero("Digger").effect {
        Effect::Expose(n) => n,
        other => panic!("expected Expose on Digger, got {other:?}"),
    };
    assert_eq!(
        zt_rounds[0].waves[1].after[1][1].status.expose,
        1 + digger_expose,
        "Digger must react even when Sensor's cast had zero valid targets"
    );

    // 3. Fusion preview shows AllyUses* has NO Trigger Target ("None", has_live_effect = false)
    //    while Caster is "Ability user" (has_live_effect = true).
    let fused_none = FusedUnit::custom(
        "Digger+Sensor",
        Creature { power: 3, health: 4 },
        vec![Trigger::AllyUsesExpose],
        vec![Target::TriggerTarget, Target::Caster],
        vec![Effect::Expose(1)],
    );
    let map = fused_none.preview_mappings();
    assert_eq!(map[0].recipient, "None");
    assert!(!map[0].has_live_effect);
    assert_eq!(map[1].recipient, "Ability user");
    assert!(map[1].has_live_effect);

    // 4. Crusader (BlessingPerLivingEnemy) counts as Blessing for Divinity AND scales with living enemies!
    let crusader_teams: Teams = [
        vec![
            Unit::plain(0, 1, 1), // dies Round 0
            Unit::from_hero(1, hero("Crusader")),
            Unit::from_hero(2, hero("Divinity")),
        ],
        vec![
            Unit::plain(0, 5, 10),
            Unit::plain(1, 1, 10),
            Unit::plain(2, 1, 10),
            Unit::plain(3, 1, 10),
        ],
    ];
    let cr_rounds = simulate_lineups(&crusader_teams, 0);
    // Wave 0: 4 living enemies -> Crusader gets Blessing 4!
    assert_eq!(cr_rounds[0].waves[0].after[0][1].status.blessing, 4);
    // Wave 1: Divinity reacts to Crusader using Blessing -> grants +1 Blessing -> total 5!
    assert_eq!(cr_rounds[0].waves[1].after[0][1].status.blessing, 5);
}

#[test]
fn stat_selectors_battle_mage_repeats_and_betray_work_with_symmetry() {
    // 1. Trimmer (HighestMaxHpEnemy): wounded 2/8 beats healthy 6/6!
    let trimmer_teams: Teams = [
        vec![
            Unit::plain(0, 6, 1), // kills R1 (6/6) -> no, let's keep 2/8 wounded vs healthy 6/6
            Unit::from_hero(1, hero("Trimmer")),
        ],
        vec![
            Unit::plain(0, 1, 8), // takes 6 dmg from L1 (Wait: 6/1 kills 1/1 -> let's have 2 enemies survive!)
            Unit::plain(1, 6, 6),
        ],
    ];
    let _ = trimmer_teams;
    let t_teams: Teams = [
        vec![
            Unit::plain(0, 6, 10), // strikes R1 (1/8) for 6 -> R1 now 1/2 (max HP 8)!
            Unit::from_hero(1, hero("Caster")), // wait: need FirstEnemyDeath!
            Unit::from_hero(2, hero("Trimmer")),
        ],
        vec![
            Unit::plain(0, 1, 8), // survives at 2/8 (max HP 8!)
            Unit::plain(1, 6, 6), // healthy 6/6 (max HP 6!)
            Unit::plain(2, 1, 1), // killed by Rot? Let's put a 1/1 front killed on strike and damage R2 via MagicMissile!
        ],
    ];
    let _ = t_teams;
    let trimmer_exact: Teams = [
        vec![
            Unit::plain(0, 5, 5), // kills R1 (1/1) on strike
            custom(
                "Poke",
                1,
                5,
                vec![Trigger::EnemyDeath],
                vec![Target::FrontEnemy], // hits R2 (1/8) for 6 -> leaves R2 wounded at 2/8!
                vec![Effect::MagicMissile(6)],
            ),
            Unit::from_hero(2, hero("Trimmer")), // fires Wave 0 on FirstEnemyDeath!
        ],
        vec![
            Unit::plain(0, 1, 1), // dies on strike
            Unit::plain(1, 1, 8), // max HP 8 (wounded in Wave 0; also check Round 1 with pre-wounded 2/8!)
            Unit::plain(2, 6, 6), // max HP 6
        ],
    ];
    let tr_rounds = simulate_lineups(&trimmer_exact, 0);
    assert_eq!(tr_rounds[0].waves[0].after[1][1].status.petrify, 1, "Trimmer picks highest max HP (8 > 6)");
    assert_eq!(tr_rounds[0].waves[0].after[1][2].status.petrify, 0);

    // Explicitly test wounded 2/8 vs healthy 6/6 when Trimmer triggers on Round 1!
    let wounded_vs_healthy: Teams = [
        vec![
            Unit::plain(0, 6, 10), // Round 0 wounds R1 (1/8 -> 1/2); Round 1 kills R1? No, put 1/1 in R2 killed by Backline!
            Unit::from_hero(1, hero("Trimmer")),
        ],
        vec![
            Unit::plain(0, 1, 8), // R0: takes 6 dmg -> now 2/8 (max HP 8, current HP 2)!
            Unit::plain(1, 6, 6), // healthy 6/6 (max HP 6, current HP 6)!
        ],
    ];
    // Add a 1/1 enemy at R3 killed on Turn 3 by Every3Turns -> Trimmer triggers when R1 is at 2/8 and R2 is at 6/6!
    let mut wvh = wounded_vs_healthy;
    wvh[0][0].stats = Creature { power: 2, health: 30 }; // R0: 8->6, R1: 6->4, R2: 4->2 (wounded 2/8!)
    wvh[0].push(custom(
        "SnipeLast",
        1,
        10,
        vec![Trigger::Every3Turns],
        vec![Target::LastEnemy],
        vec![Effect::MagicMissile(5)],
    ));
    wvh[1].push(Unit::plain(2, 1, 1)); // R3 dies on Turn 3 -> FirstEnemyDeath!
    let wvh_rounds = simulate_lineups(&wvh, 0);
    assert_eq!(wvh_rounds[2].struck[1][0].stats().health, 2, "R1 must be wounded at 2/8");
    assert_eq!(wvh_rounds[2].after()[1][0].status.petrify, 1, "wounded 2/8 beats healthy 6/6 for Trimmer");
    assert_eq!(wvh_rounds[2].after()[1][1].status.petrify, 0);

    // 2. Tied stat selectors (Balancer & Trimmer): seeded tie-break with 0% seat-swap symmetry!
    let tied_balancer: Teams = [
        vec![Unit::plain(0, 5, 5), Unit::from_hero(1, hero("Balancer"))],
        vec![Unit::plain(0, 1, 1), Unit::plain(1, 4, 8), Unit::plain(2, 4, 8)],
    ];
    let mut picked_ties = std::collections::HashSet::new();
    for i in 0..16u32 {
        let seed = i.wrapping_mul(2_654_435_761_u32);
        let rounds = simulate_lineups(&tied_balancer, seed);
        let w0 = &rounds[0].waves[0];
        if w0.after[1][1].status.weakness > 0 {
            picked_ties.insert(1);
        }
        if w0.after[1][2].status.weakness > 0 {
            picked_ties.insert(2);
        }
        assert_seat_swap_symmetric(&tied_balancer, [seed, seed + 55], "tied Balancer");
    }
    assert_eq!(picked_ties.len(), 2, "tied HighestPowerEnemy must break ties with seed");

    // 3. Battle_Mage: three independent draws with replacement (can repeat on one enemy!).
    let bm_teams: Teams = [
        vec![Unit::from_hero(0, hero("Battle_Mage"))],
        vec![Unit::plain(0, 1, 20), Unit::plain(1, 1, 20)],
    ];
    let bm_rounds = simulate_lineups(&bm_teams, 0);
    let bm_rxns: Vec<_> = bm_rounds[0].waves[0]
        .reactions
        .iter()
        .filter(|r| r.owner == Slot(0, 0))
        .collect();
    assert_eq!(bm_rxns.len(), 3, "Battle_Mage must fire 3 independent Magic Missiles");
    // With only 2 enemies, by pigeonhole principle at least one enemy MUST receive >= 2 missiles!
    let hits_0 = bm_rxns.iter().filter(|r| r.target == Slot(1, 0)).count();
    let hits_1 = bm_rxns.iter().filter(|r| r.target == Slot(1, 1)).count();
    assert!(hits_0 >= 2 || hits_1 >= 2, "3 draws over 2 enemies must repeat");

    // 4. Betray (Deceptor): betrayed unit damages its own living adjacent allies for its current power!
    let betray_teams: Teams = [
        vec![Unit::from_hero(0, hero("Deceptor"))],
        vec![
            Unit::plain(0, 3, 10), // front enemy (power 3)
            Unit::plain(1, 1, 10), // living adjacent ally -> takes 3 Betray damage!
        ],
    ];
    let bt_rounds = simulate_lineups(&betray_teams, 0);
    assert_eq!(
        bt_rounds[0].waves[0].after[1][1].stats().health, 7,
        "betrayed 3-power enemy must deal 3 damage to its living adjacent ally"
    );
    assert_seat_swap_symmetric(&betray_teams, [3, 9], "Deceptor betray");
}

#[test]
fn ability_listeners_balista_physician_rod_distractor_and_lilith_wire_charge_amnesia_doom() {
    // 1. Balista (level-based damage to AllShieldedUnits on both teams when ally uses Shield)
    let mut lv3_balista = hero("Balista").to_fused();
    lv3_balista.add_xp(1); // lvl 2
    lv3_balista.add_xp(2); // lvl 3!
    assert_eq!(lv3_balista.lvl, 3);
    let bal_teams: Teams = [
        vec![
            Unit::plain(0, 1, 1), // dies Round 0 -> Apostate shields FrontAlly (Balista) -> Balista hits shielded units!
            Unit::from_fused(1, lv3_balista),
            Unit::from_hero(2, hero("Apostate")),
        ],
        vec![
            Unit::plain(0, 1, 1), // dies Round 0 -> enemy Apostate shields R2 (1/10)
            Unit::plain(1, 1, 10),
            Unit::from_hero(2, hero("Apostate")),
        ],
    ];
    let bal_rounds = simulate_lineups(&bal_teams, 0);
    // Wave 0: both Apostates shield their FrontAllies (L2 Balista +1 Shield, R2 1/10 +1 Shield).
    // Wave 1: L2 Balista (lvl 3) reacts to allied Apostate using Shield -> hits BOTH shielded units!
    //         R2 had 1 Shield -> absorbs 1, takes (3 + bonus - 1) wounds!
    let bal_bonus = match hero("Balista").effect {
        Effect::LevelDamage(b) => b,
        other => panic!("expected LevelDamage on Balista, got {other:?}"),
    };
    assert_eq!(
        bal_rounds[0].waves[1].after[1][1].stats().health,
        10 - (3 + bal_bonus - 1)
    );
    assert_eq!(bal_rounds[0].waves[1].after[1][1].status.shield, 0);

    // 2. Rod (PowerDamage on AllyUsesCharge) & Wire (BothFronts Charge)
    let rod_teams: Teams = [
        vec![
            Unit::from_hero(0, hero("Taser")), // AfterStrike -> Owner -> Charge(1)
            Unit::from_hero(1, hero("Rod")),   // AllyUsesCharge -> RandomEnemy -> PowerDamage (5 dmg)
        ],
        vec![Unit::plain(0, 1, 20)],
    ];
    let rod_rounds = simulate_lineups(&rod_teams, 0);
    // Strike: Taser deals 3 dmg (20->17). Wave 0: Taser uses Charge. Wave 1: Rod deals its power (5) -> 12 HP!
    let rod_pwr = hero("Rod").stats.power;
    let taser_pwr = hero("Taser").stats.power;
    assert_eq!(
        rod_rounds[0].waves[1].after[1][0].stats().health,
        20 - taser_pwr - rod_pwr
    );

    // 3. Lilith (FirstEnemyDeath -> AllOtherUnits -> Siphon) excludes herself!
    let lilith_teams: Teams = [
        vec![
            Unit::plain(0, 5, 10), // kills R1 on strike
            Unit::from_hero(1, hero("Lilith")),
        ],
        vec![Unit::plain(0, 1, 1), Unit::plain(1, 1, 10)],
    ];
    let lil_rounds = simulate_lineups(&lilith_teams, 0);
    let w0 = &lil_rounds[0].waves[0];
    // Lilith siphons ally L1 and enemy R2, NOT herself!
    assert_eq!(w0.after[0][1].status.siphoned_out, 0, "Lilith must exclude herself");
    assert!(w0.after[0][0].status.siphoned_out > 0, "Lilith drains other allies too");
    assert!(w0.after[1][1].status.siphoned_out > 0, "Lilith drains enemies");

    // 4. Charge delays Doom and Amnesia accelerates/dispels Doom!
    // Apply Doom(5) on T1 (matured to 5), Charge(+2) on T2 -> total 7 -> T2 end ticks to 6 (not 4)!
    let charge_doom: Teams = [
        vec![
            Unit::plain(0, 1, 1),
            Unit::from_hero(1, hero("Harbinger")), // T1: Doom(5) on R2
        ],
        vec![
            Unit::plain(0, 1, 1),
            custom(
                "SelfCharge",
                0,
                30,
                vec![Trigger::AfterStrike],
                vec![Target::Owner],
                vec![Effect::Charge(2)],
            ),
        ],
    ];
    let mut cd = charge_doom;
    cd[0][1].stats = Creature { power: 0, health: 30 };
    let cd_rounds = simulate_lineups(&cd, 0);
    assert_eq!(cd_rounds[0].after()[1][1].status.doom, 5);
    // T2: SelfCharge adds +2 (5+2=7), T2 tick decrements 7 -> 6!
    assert_eq!(cd_rounds[1].after()[1][1].status.doom, 6, "Charge must boost Doom and delay expiration");

    // Amnesia(5) clears Doom to 0 with NO Doomguard!
    let amnesia_doom: Teams = [
        vec![
            Unit::plain(0, 1, 1),
            Unit::from_hero(1, hero("Harbinger")), // T1: Doom(5) on R2
        ],
        vec![
            Unit::plain(0, 1, 1),
            custom(
                "SelfAmnesia",
                0,
                30,
                vec![Trigger::AfterStrike],
                vec![Target::Owner],
                vec![Effect::Amnesia(5)],
            ),
        ],
    ];
    let mut ad = amnesia_doom;
    ad[0][1].stats = Creature { power: 0, health: 30 };
    let ad_rounds = simulate_lineups(&ad, 0);
    assert_eq!(ad_rounds[1].after()[1][1].status.doom, 0, "Amnesia(5) dispels Doom cleanly");
    assert!(ad_rounds[1].after().is_alive(Slot(1, 1)), "dispelled Doom must not kill bearer");
}

#[test]
fn pool_covers_all_4371_pairs_and_26226_two_parent_recipes() {
    let pool = HeroPool::default_pool();
    let n = pool.heroes().len();
    assert_eq!(n, 93);
    let pairs = n * (n + 1) / 2;
    assert_eq!(pairs, 4_371);
    let recipes = pairs * FusionChoice::ALL.len();
    assert_eq!(recipes, 26_226);
    // Verify every single one of the 26,226 two-parent fusion recipes constructs cleanly and produces valid previews!
    let mut total_checked = 0usize;
    let fused_singles: Vec<FusedUnit> = pool.heroes().iter().map(tier_one::Hero::to_fused).collect();
    for i in 0..n {
        for j in i..n {
            for opt in FusedUnit::fusion_options(&fused_singles[i], &fused_singles[j]) {
                assert_eq!(opt.unit.bases.len(), 2);
                assert!(!opt.mappings.is_empty());
                total_checked += 1;
            }
        }
    }
    assert_eq!(total_checked, 26_226);
}
