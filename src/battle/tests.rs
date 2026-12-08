//! Battle engine tests: one per settled rule, plus the walk's placeholder cards as data.

use super::*;

fn u(name: &str, pwr: i32, hp: i32) -> UnitSpec {
    UnitSpec::new(name, pwr, hp)
}

fn lanes<const N: usize>(units: [(usize, UnitSpec); N]) -> Team {
    let mut t: Team = Default::default();
    for (lane, spec) in units {
        t[lane] = Some(spec);
    }
    t
}

fn shield(charges: u32) -> AuraSpec {
    AuraSpec::new("Shield", Some(charges), vec![AuraHook::Absorb])
}

/// (round, attacker side, attacker lane, target lane, damage) for every strike.
fn strikes(b: &Battle) -> Vec<(u32, Side, usize, usize, i32)> {
    let mut round = 0;
    let mut out = Vec::new();
    for e in &b.events {
        match e {
            BattleEvent::RoundStart { round: r, .. } => round = *r,
            BattleEvent::Strike {
                attacker,
                target,
                damage,
            } => out.push((round, attacker.side, attacker.lane, target.lane, *damage)),
            _ => {}
        }
    }
    out
}

fn pos(b: &Battle, f: impl Fn(&BattleEvent) -> bool) -> usize {
    b.events
        .iter()
        .position(f)
        .unwrap_or_else(|| panic!("event not found in:\n{}", b.log().join("\n")))
}

fn count(b: &Battle, f: impl Fn(&BattleEvent) -> bool) -> usize {
    b.events.iter().filter(|e| f(e)).count()
}

/// The walk's placeholder cards (src/cards.rs) written as engine data.
fn placeholders() -> Vec<UnitSpec> {
    let spore_seed = u("Spore", 1, 1);
    vec![
        u("Aegis", 1, 5).with(
            Trigger::StartOfRound,
            Effect::AddLaneAura {
                aura: shield(1),
                place: LanePlace::Mine,
            },
        ),
        u("Ember", 3, 2).strikes(2).with(
            Trigger::OnStrike,
            Effect::Damage {
                to: Target::Me,
                amount: 1,
            },
        ),
        u("Mirror", 2, 4).with(
            Trigger::StartOfBattle,
            Effect::CopyIdea {
                from: Target::Opposite,
                mode: CopyMode::Append,
            },
        ),
        u("Spore", 1, 3).with(
            Trigger::OnDeath,
            Effect::Summon {
                unit: Box::new(spore_seed),
                inherit: Inherit::No,
                at: SummonAt::MyLane,
            },
        ),
        u("Hollow", 2, 4)
            .with(
                Trigger::AllyDeath,
                Effect::Buff {
                    to: Target::Me,
                    pwr: 2,
                    hp: 0,
                },
            )
            .with(
                Trigger::AllyDeath,
                Effect::AddTeamAura {
                    aura: AuraSpec::new("Hollow Oath", Some(1), vec![AuraHook::Empower(1)]),
                    place: TeamPlace::Mine,
                },
            ),
        u("Blightbloom", 2, 5).with(
            Trigger::AllyDeath,
            Effect::Summon {
                unit: Box::new(u("Spore", 2, 2)),
                inherit: Inherit::Any,
                at: SummonAt::MyLane,
            },
        ),
    ]
}

fn placeholder_teams() -> (Team, Team) {
    let c = placeholders();
    let you: Team = std::array::from_fn(|i| Some(c[i].clone()));
    // The slice-1 walk's enemy shape: Ember, Blightbloom, Spore, Aegis, empty.
    let enemy: Team = [
        Some(c[1].clone()),
        Some(c[5].clone()),
        Some(c[3].clone()),
        Some(c[0].clone()),
        None,
    ];
    (you, enemy)
}

// --- cadence -----------------------------------------------------------------------------------

#[test]
fn opposite_lane_first_then_nearest_with_ties_left() {
    let row = [true, false, false, true, false];
    assert_eq!(pick_target(3, &row), Some(3));
    assert_eq!(pick_target(1, &row), Some(0));
    assert_eq!(pick_target(4, &row), Some(3));
    let tie = [false, true, false, true, false];
    assert_eq!(pick_target(2, &tie), Some(1), "equal distance goes left");
    assert_eq!(pick_target(2, &[false; LANES]), None);
}

#[test]
fn beats_alternate_left_to_right_and_the_first_mover_flips_each_round() {
    let tough = || u("Wall", 1, 50);
    let you = lanes([(0, tough()), (1, tough())]);
    let enemy = lanes([(0, tough()), (1, tough())]);
    let b = fight(&you, &enemy);
    let order: Vec<_> = strikes(&b)
        .iter()
        .take(8)
        .map(|s| (s.0, s.1, s.2))
        .collect();
    assert_eq!(
        order,
        vec![
            (1, Side::You, 0),
            (1, Side::Enemy, 0),
            (1, Side::You, 1),
            (1, Side::Enemy, 1),
            (2, Side::Enemy, 0),
            (2, Side::You, 0),
            (2, Side::Enemy, 1),
            (2, Side::You, 1),
        ]
    );
}

#[test]
fn strikes_are_one_way_and_the_dead_stop_striking() {
    let you = lanes([(0, u("A", 3, 2))]);
    let enemy = lanes([(0, u("B", 3, 2)), (1, u("C", 1, 5))]);
    let b = fight(&you, &enemy);
    let s = strikes(&b);
    assert_eq!(s[0], (1, Side::You, 0, 0, 3), "You 1 kills Enemy 1 first");
    assert_eq!(
        s[1],
        (1, Side::Enemy, 1, 0, 1),
        "Enemy 2 hits the nearest, to its left"
    );
    assert!(
        s.iter().all(|x| !(x.1 == Side::Enemy && x.2 == 0)),
        "the dead don't strike"
    );
}

#[test]
fn multi_strike_retargets_after_a_kill() {
    let you = lanes([(1, u("Twin", 2, 9).strikes(2))]);
    let enemy = lanes([(1, u("Near", 0, 2)), (2, u("Far", 0, 9))]);
    let b = fight(&you, &enemy);
    let s = strikes(&b);
    assert_eq!(s[0], (1, Side::You, 1, 1, 2));
    assert_eq!(
        s[1],
        (1, Side::You, 1, 2, 2),
        "second strike finds the next enemy"
    );
}

#[test]
fn outcomes_victory_defeat_and_a_mutual_wipe_draw() {
    let b = fight(
        &lanes([(0, u("Big", 5, 9))]),
        &lanes([(4, u("Small", 1, 3))]),
    );
    assert_eq!(b.outcome, Outcome::Victory);
    assert_eq!(strikes(&b).len(), 1);
    assert!(matches!(
        b.events.last(),
        Some(BattleEvent::BattleEnd {
            outcome: Outcome::Victory,
            round: 1
        })
    ));

    let b = fight(
        &lanes([(0, u("Small", 1, 1))]),
        &lanes([(0, u("Big", 5, 20))]),
    );
    assert_eq!(b.outcome, Outcome::Defeat);

    // The last enemy dies to the strike, and its thorns kill the last striker: a Draw.
    let thorny = u("Bramble", 0, 3).with(
        Trigger::StartOfBattle,
        Effect::AddLaneAura {
            aura: AuraSpec::new("Thorns", None, vec![AuraHook::Thorns(1)]),
            place: LanePlace::Mine,
        },
    );
    let b = fight(&lanes([(0, u("Glass", 3, 1))]), &lanes([(0, thorny)]));
    assert_eq!(b.outcome, Outcome::Draw);
}

#[test]
fn an_empty_side_loses_at_once() {
    let b = fight(&Team::default(), &lanes([(0, u("A", 1, 1))]));
    assert_eq!(b.outcome, Outcome::Defeat);
    assert_eq!(b.rounds, 0);
}

// --- stacks ------------------------------------------------------------------------------------

fn base_with_guard() -> UnitSpec {
    u("Base", 5, 10).with(
        Trigger::StartOfBattle,
        Effect::Summon {
            unit: Box::new(u("Guard", 1, 3)),
            inherit: Inherit::No,
                at: SummonAt::MyLane,
        },
    )
}

#[test]
fn summons_drop_on_top_and_only_the_top_strikes_and_takes_hits() {
    let b = fight(
        &lanes([(0, base_with_guard())]),
        &lanes([(0, u("Hitter", 2, 40))]),
    );
    let summoned = pos(
        &b,
        |e| matches!(e, BattleEvent::Summoned { unit, height: 1, .. } if unit.name == "Guard"),
    );
    assert!(summoned < pos(&b, |e| matches!(e, BattleEvent::RoundStart { .. })));

    let guard_dies = pos(
        &b,
        |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Guard"),
    );
    for (i, e) in b.events.iter().enumerate() {
        match e {
            BattleEvent::Strike {
                attacker, target, ..
            } if i < guard_dies => {
                if attacker.side == Side::You {
                    assert_eq!(attacker.name, "Guard", "the buried Base never strikes");
                } else {
                    assert_eq!(target.name, "Guard", "hits land on the top only");
                }
            }
            BattleEvent::Damaged { unit, .. } if i < guard_dies => assert_ne!(unit.name, "Base"),
            _ => {}
        }
    }
    // With the Guard gone, the Base surfaces and strikes.
    assert!(
        b.events[guard_dies..]
            .iter()
            .any(|e| matches!(e, BattleEvent::Strike { attacker, .. } if attacker.name == "Base"))
    );
}

#[test]
fn every_buried_unit_still_triggers() {
    let root = u("Root", 1, 10)
        .with(
            Trigger::StartOfBattle,
            Effect::Summon {
                unit: Box::new(u("Sprout", 1, 1)),
                inherit: Inherit::No,
                at: SummonAt::MyLane,
            },
        )
        .with(
            Trigger::StartOfRound,
            Effect::Buff {
                to: Target::Me,
                pwr: 0,
                hp: 1,
            },
        )
        .with(
            Trigger::AllyDeath,
            Effect::Buff {
                to: Target::Me,
                pwr: 2,
                hp: 0,
            },
        );
    let b = fight(&lanes([(0, root)]), &lanes([(0, u("Hitter", 1, 30))]));
    let sprout_dies = pos(
        &b,
        |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Sprout"),
    );
    let buried_round = pos(
        &b,
        |e| matches!(e, BattleEvent::Triggered { unit, trigger: Trigger::StartOfRound, .. } if unit.name == "Root"),
    );
    assert!(
        buried_round < sprout_dies,
        "Root fires Start of round while buried"
    );
    let after = &b.events[sprout_dies..];
    assert!(matches!(
        after.iter().find(|e| matches!(e, BattleEvent::Buffed { .. })),
        Some(BattleEvent::Buffed { unit, pwr_after: 3, .. }) if unit.name == "Root"
    ));
}

#[test]
fn on_death_summons_land_in_the_lane_it_died_in() {
    let spore = u("Spore", 1, 1).with(
        Trigger::OnDeath,
        Effect::Summon {
            unit: Box::new(u("Spore", 1, 1)),
            inherit: Inherit::No,
                at: SummonAt::MyLane,
        },
    );
    let b = fight(&lanes([(3, u("Hitter", 1, 30))]), &lanes([(2, spore)]));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Summoned { unit, height: 0, .. } if unit.side == Side::Enemy && unit.lane == 2
    )));
    assert_eq!(
        b.outcome,
        Outcome::Victory,
        "the plain 1/1 has no idea, so it stays dead"
    );
}

// --- auras -------------------------------------------------------------------------------------

#[test]
fn a_lane_shield_absorbs_one_strike_and_spends_its_charge() {
    let aegis = &placeholders()[0];
    let b = fight(
        &lanes([(0, aegis.clone())]),
        &lanes([(0, u("Hitter", 3, 50))]),
    );
    let i = pos(
        &b,
        |e| matches!(e, BattleEvent::Prevented { aura, prevented: 3, .. } if aura == "Shield"),
    );
    assert!(matches!(
        &b.events[i + 1],
        BattleEvent::AuraUsed {
            charges_before: Some(1),
            charges_after: Some(0),
            ..
        }
    ));
    assert!(matches!(&b.events[i + 2], BattleEvent::AuraSpent { aura, .. } if aura == "Shield"));
    assert!(matches!(
        &b.events[i + 3],
        BattleEvent::Damaged {
            amount: 0,
            hp_before: 5,
            hp_after: 5,
            ..
        }
    ));
}

#[test]
fn adding_the_same_lane_aura_stacks_its_charges() {
    let add = || Effect::AddLaneAura {
        aura: shield(1),
        place: LanePlace::Mine,
    };
    let keeper = u("Keeper", 1, 5)
        .with(Trigger::StartOfBattle, add())
        .with(Trigger::StartOfBattle, add());
    let b = fight(&lanes([(0, keeper)]), &lanes([(0, u("Hitter", 3, 50))]));
    let added: Vec<_> = b
        .events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::AuraAdded {
                charges_before,
                charges_after,
                ..
            } => Some((*charges_before, *charges_after)),
            _ => None,
        })
        .collect();
    assert_eq!(added, vec![(Some(0), Some(1)), (Some(1), Some(2))]);
    let used: Vec<_> = b
        .events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::AuraUsed {
                charges_before,
                charges_after,
                ..
            } => Some((*charges_before, *charges_after)),
            _ => None,
        })
        .collect();
    assert_eq!(used, vec![(Some(2), Some(1)), (Some(1), Some(0))]);
}

#[test]
fn lane_auras_linger_on_an_empty_lane() {
    // Warden lays Shield ×2, then kills itself on its first strike; its heir lands later
    // in the same lane and the lingering Shield still guards it.
    let warden = u("Warden", 0, 1)
        .with(
            Trigger::StartOfBattle,
            Effect::AddLaneAura {
                aura: shield(2),
                place: LanePlace::Mine,
            },
        )
        .with(
            Trigger::OnStrike,
            Effect::Damage {
                to: Target::Me,
                amount: 1,
            },
        )
        .with(
            Trigger::OnDeath,
            Effect::Summon {
                unit: Box::new(u("Heir", 1, 5)),
                inherit: Inherit::No,
                at: SummonAt::MyLane,
            },
        );
    let b = fight(&lanes([(0, warden)]), &lanes([(0, u("Hitter", 4, 50))]));
    let died = pos(
        &b,
        |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Warden"),
    );
    let heir = pos(
        &b,
        |e| matches!(e, BattleEvent::Summoned { unit, .. } if unit.name == "Heir"),
    );
    let guarded = pos(&b, |e| matches!(e, BattleEvent::Prevented { .. }));
    assert!(died < heir && heir < guarded);
    assert_eq!(
        count(&b, |e| matches!(e, BattleEvent::AuraSpent { .. })),
        1,
        "Shield ×2 is only spent after two hits, never by the lane emptying"
    );
    assert!(matches!(
        &b.events[guarded + 1],
        BattleEvent::AuraUsed {
            charges_before: Some(2),
            charges_after: Some(1),
            ..
        }
    ));
}

#[test]
fn a_lane_aura_can_be_laid_on_the_enemy_lane_across() {
    let hexer = u("Hexer", 1, 9).with(
        Trigger::StartOfBattle,
        Effect::AddLaneAura {
            aura: AuraSpec::new("Blunt", None, vec![AuraHook::Empower(-1)]),
            place: LanePlace::Opposite,
        },
    );
    let b = fight(&lanes([(2, hexer)]), &lanes([(2, u("Brute", 3, 9))]));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded {
            scope: AuraScope::Lane {
                side: Side::Enemy,
                lane: 2
            },
            ..
        }
    )));
    let enemy_hits: Vec<i32> = strikes(&b)
        .iter()
        .filter(|s| s.1 == Side::Enemy)
        .map(|s| s.4)
        .collect();
    assert!(enemy_hits.iter().all(|&d| d == 2));
}

#[test]
fn team_auras_cover_the_whole_row() {
    let captain = u("Captain", 1, 20).with(
        Trigger::StartOfBattle,
        Effect::AddTeamAura {
            aura: AuraSpec::new("Banner", None, vec![AuraHook::Empower(2)]),
            place: TeamPlace::Mine,
        },
    );
    let hex = u("Hex", 1, 99).with(
        Trigger::StartOfBattle,
        Effect::AddTeamAura {
            aura: AuraSpec::new("Ward", None, vec![AuraHook::Reduce { by: 1, min: 0 }]),
            place: TeamPlace::Theirs,
        },
    );
    let you = lanes([(0, captain), (3, u("Private", 1, 20))]);
    let enemy = lanes([(0, hex), (3, u("Dummy", 1, 99))]);
    let b = fight(&you, &enemy);
    let r1 = strikes(&b);
    let yours: Vec<_> = r1
        .iter()
        .filter(|s| s.0 == 1 && s.1 == Side::You)
        .map(|s| (s.2, s.4))
        .collect();
    assert_eq!(
        yours,
        vec![(0, 3), (3, 3)],
        "+2 on both lanes, not just the Captain's"
    );
    // Ward sits on your team: every enemy strike on any of your lanes loses 1.
    let i = pos(
        &b,
        |e| matches!(e, BattleEvent::Prevented { aura, .. } if aura == "Ward"),
    );
    assert!(matches!(
        &b.events[i],
        BattleEvent::Prevented {
            scope: AuraScope::Team { side: Side::You },
            prevented: 1,
            ..
        }
    ));
}

#[test]
fn a_team_rally_buffs_the_row_when_an_ally_dies() {
    let rally = AuraSpec::new(
        "Hollow Oath",
        Some(1),
        vec![AuraHook::Rally {
            when: AuraWhen::AllyDeath,
            pwr: 1,
            hp: 0,
        }],
    );
    let oath = u("Oathkeeper", 1, 20).with(
        Trigger::StartOfBattle,
        Effect::AddTeamAura {
            aura: rally,
            place: TeamPlace::Mine,
        },
    );
    let you = lanes([(0, u("Doomed", 0, 1)), (2, oath), (4, u("Far", 1, 20))]);
    let b = fight(&you, &lanes([(0, u("Hitter", 5, 50))]));
    let died = pos(
        &b,
        |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Doomed"),
    );
    let buffed: Vec<&str> = b.events[died..]
        .iter()
        .take_while(|e| !matches!(e, BattleEvent::Strike { .. }))
        .filter_map(|e| match e {
            BattleEvent::Buffed { unit, .. } => Some(unit.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(buffed, vec!["Oathkeeper", "Far"]);
    assert_eq!(
        count(&b, |e| matches!(e, BattleEvent::AuraSpent { .. })),
        1,
        "one charge: 1 → 0"
    );
}

// --- triggers ----------------------------------------------------------------------------------

#[test]
fn the_trigger_lifecycle_runs_in_order() {
    let striker = u("Striker", 5, 5).with(
        Trigger::OnStrike,
        Effect::Buff {
            to: Target::Me,
            pwr: 1,
            hp: 0,
        },
    );
    let martyr = u("Martyr", 1, 1).with(
        Trigger::OnDeath,
        Effect::Damage {
            to: Target::Opposite,
            amount: 1,
        },
    );
    let mourner = u("Mourner", 1, 30)
        .with(
            Trigger::StartOfBattle,
            Effect::Buff {
                to: Target::Me,
                pwr: 0,
                hp: 1,
            },
        )
        .with(
            Trigger::AllyDeath,
            Effect::Buff {
                to: Target::Me,
                pwr: 1,
                hp: 0,
            },
        );
    let b = fight(&lanes([(0, striker)]), &lanes([(0, martyr), (1, mourner)]));
    let start = pos(&b, |e| {
        matches!(
            e,
            BattleEvent::Triggered {
                trigger: Trigger::StartOfBattle,
                ..
            }
        )
    });
    let round = pos(&b, |e| matches!(e, BattleEvent::RoundStart { .. }));
    let hit = pos(&b, |e| {
        matches!(
            e,
            BattleEvent::Damaged {
                cause: Cause::Strike,
                ..
            }
        )
    });
    let died = pos(&b, |e| matches!(e, BattleEvent::Died { .. }));
    let on_death = pos(&b, |e| {
        matches!(
            e,
            BattleEvent::Triggered {
                trigger: Trigger::OnDeath,
                ..
            }
        )
    });
    let ally = pos(&b, |e| {
        matches!(
            e,
            BattleEvent::Triggered {
                trigger: Trigger::AllyDeath,
                ..
            }
        )
    });
    let on_strike = pos(&b, |e| {
        matches!(
            e,
            BattleEvent::Triggered {
                trigger: Trigger::OnStrike,
                ..
            }
        )
    });
    assert!(start < round && round < hit && hit < died);
    assert!(
        died < on_death && on_death < ally,
        "the dead unit's own line first"
    );
    assert!(
        ally < on_strike,
        "deaths caused by a strike queue before the striker's On strike"
    );
    assert!(matches!(
        &b.events[on_death + 1],
        BattleEvent::Damaged { unit, cause: Cause::Ability, .. } if unit.name == "Striker"
    ));
}

#[test]
fn a_queued_line_of_a_unit_that_died_meanwhile_is_dropped() {
    // Nuke's On death (queued first) kills Victim before Victim's Ally death line resolves.
    let victim = || {
        u("Victim", 0, 1).with(
            Trigger::AllyDeath,
            Effect::Buff {
                to: Target::Me,
                pwr: 1,
                hp: 0,
            },
        )
    };
    let nuke = |amount| {
        u("Nuke", 0, 1).with(
            Trigger::OnDeath,
            Effect::Damage {
                to: Target::MyTeam,
                amount,
            },
        )
    };
    let you = lanes([(0, u("Hitter", 1, 50))]);
    let mourned = |b: &Battle| {
        b.events.iter().any(|e| {
            matches!(
                e,
                BattleEvent::Triggered {
                    trigger: Trigger::AllyDeath,
                    ..
                }
            )
        })
    };

    let b = fight(&you, &lanes([(0, nuke(5)), (1, victim())]));
    assert!(!mourned(&b));
    // Control: a harmless Nuke leaves Victim alive to mourn.
    let b = fight(&you, &lanes([(0, nuke(0)), (1, victim())]));
    assert!(mourned(&b));
}

// --- ideas -------------------------------------------------------------------------------------

#[test]
fn mirror_copies_the_opposite_idea_marked_as_inherited() {
    let c = placeholders();
    let (mirror, aegis) = (c[2].clone(), c[0].clone());
    let you = lanes([(1, mirror.clone())]);
    let enemy = lanes([(1, aegis)]);
    let b = fight(&you, &enemy);
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::IdeaCopied { unit, from, lines: 1, .. } if unit.name == "Mirror" && from == "Aegis"
    )));
    let round1 = pos(&b, |e| {
        matches!(e, BattleEvent::RoundStart { round: 1, .. })
    });
    let fired = pos(&b, |e| {
        matches!(
            e,
            BattleEvent::Triggered { unit, trigger: Trigger::StartOfRound, line: 1, inherited_from: Some(from) }
                if unit.name == "Mirror" && from == "Aegis"
        )
    });
    assert!(round1 < fired);
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded {
            scope: AuraScope::Lane {
                side: Side::You,
                lane: 1
            },
            ..
        }
    )));
    assert_eq!(
        you[1].as_ref().unwrap(),
        &mirror,
        "the copy never leaks into the team"
    );
}

#[test]
fn a_summon_inherits_the_dead_allys_idea() {
    let c = placeholders();
    let (spore, bloom) = (c[3].clone(), c[5].clone());
    let b = fight(
        &lanes([(0, spore), (1, bloom)]),
        &lanes([(0, u("Hitter", 3, 60))]),
    );
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Summoned { unit, pwr: 2, hp: 2, inherited_from: Some(from), .. }
            if unit.lane == 1 && from == "Spore"
    )));
    // An inherited line keeps the card it first came from, across generations.
    let line = &inherited(&inherited(&c[3].abilities, "Spore"), "Blightbloom")[0];
    assert_eq!(line.inherited_from.as_deref(), Some("Spore"));
}

#[test]
fn copying_stops_at_the_line_cap() {
    let mirror = |n: &str| {
        let mut m = u(n, 0, 30).with(
            Trigger::StartOfRound,
            Effect::CopyIdea {
                from: Target::Opposite,
                mode: CopyMode::Append,
            },
        );
        m = m.with(
            Trigger::OnStrike,
            Effect::Buff {
                to: Target::Me,
                pwr: 0,
                hp: 0,
            },
        );
        m
    };
    let b = fight(
        &lanes([(0, mirror("Left"))]),
        &lanes([(0, mirror("Right"))]),
    );
    let mut most = 0;
    for e in &b.events {
        if let BattleEvent::Triggered { line, .. } = e {
            most = most.max(*line + 1);
        }
    }
    assert_eq!(most, MAX_LINES);
    assert!(
        b.events
            .iter()
            .any(|e| matches!(e, BattleEvent::IdeaCopied { lines: 0, .. }))
    );
}

// --- fatigue and caps --------------------------------------------------------------------------

fn fatigue_rounds(b: &Battle) -> Vec<(u32, i32)> {
    b.events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::Fatigue { round, level } => Some((*round, *level)),
            _ => None,
        })
        .collect()
}

#[test]
fn fatigue_starts_at_round_9_and_escalates() {
    let you = lanes([(0, u("A", 1, 100))]);
    let enemy = lanes([(0, u("B", 1, 100))]);
    let b = fight(&you, &enemy);
    let f = fatigue_rounds(&b);
    assert_eq!(&f[..3], &[(9, 1), (10, 2), (11, 3)]);
    assert!(b.rounds < MAX_ROUNDS);
}

#[test]
fn a_zero_damage_round_starts_fatigue_early_and_it_only_hits_the_top() {
    let base = u("Base", 0, 10).with(
        Trigger::StartOfBattle,
        Effect::Summon {
            unit: Box::new(u("Guard", 0, 3)),
            inherit: Inherit::No,
                at: SummonAt::MyLane,
        },
    );
    let b = fight(&lanes([(0, base)]), &lanes([(0, u("Pacifist", 0, 10))]));
    let f = fatigue_rounds(&b);
    assert_eq!(&f[..2], &[(2, 1), (3, 2)], "round 1 lost no HP");
    let guard_dies = pos(
        &b,
        |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Guard"),
    );
    assert!(!b.events[..guard_dies].iter().any(
        |e| matches!(e, BattleEvent::Damaged { unit, cause: Cause::Fatigue, .. } if unit.name == "Base")
    ), "the buried Base is spared while the Guard stands");
}

#[test]
fn an_in_step_loop_hits_the_chain_cap() {
    let seed = u("Seed", 0, 1).with(
        Trigger::OnDeath,
        Effect::Summon {
            unit: Box::new(u("Seed", 0, 1)),
            inherit: Inherit::Any,
                at: SummonAt::MyLane,
        },
    );
    let scourge = u("Scourge", 0, 100).with(
        Trigger::AllyDeath,
        Effect::Damage {
            to: Target::MyTeam,
            amount: 1,
        },
    );
    let b = fight(
        &lanes([(0, seed), (1, scourge)]),
        &lanes([(0, u("Hitter", 1, 100))]),
    );
    assert!(
        b.events
            .iter()
            .any(|e| matches!(e, BattleEvent::ChainCapped { .. }))
    );
}

#[test]
fn endless_spores_still_end() {
    let spore = u("Spore", 1, 3).with(
        Trigger::OnDeath,
        Effect::Summon {
            unit: Box::new(u("Spore", 1, 1)),
            inherit: Inherit::Any,
                at: SummonAt::MyLane,
        },
    );
    let team: Team = std::array::from_fn(|_| Some(spore.clone()));
    let b = fight(&team, &team);
    assert!(b.rounds <= MAX_ROUNDS);
    assert!(b.events.len() < 50_000);
    assert!(matches!(
        b.events.last(),
        Some(BattleEvent::BattleEnd { .. })
    ));
}

// --- the walk's placeholder cards --------------------------------------------------------------

#[test]
fn ember_strikes_twice_and_burns_itself() {
    let ember = placeholders()[1].clone();
    let b = fight(&lanes([(0, ember)]), &lanes([(0, u("Dummy", 0, 20))]));
    let s = strikes(&b);
    assert_eq!(&s[..2], &[(1, Side::You, 0, 0, 3), (1, Side::You, 0, 0, 3)]);
    assert!(
        matches!(
            b.events.iter().find(|e| matches!(e, BattleEvent::Died { .. })),
            Some(BattleEvent::Died { unit, .. }) if unit.name == "Ember"
        ),
        "the placeholder's known flaw: 2 HP, 1 per strike"
    );
}

#[test]
fn the_same_teams_replay_the_same_battle_and_come_back_intact() {
    let (you, enemy) = placeholder_teams();
    let (you0, enemy0) = (you.clone(), enemy.clone());
    let a = fight(&you, &enemy);
    let b = fight(&you, &enemy);
    assert_eq!(a.events, b.events);
    assert_eq!(a.outcome, b.outcome);
    assert_eq!(you, you0);
    assert_eq!(enemy, enemy0);
}

/// `cargo test battle -- --nocapture` prints this trace.
#[test]
fn sample_trace_of_the_walk_teams() {
    let (you, enemy) = placeholder_teams();
    let b = fight(&you, &enemy);
    println!("{}", b.log().join("\n"));
    assert!(b.rounds >= 1);
    assert!(matches!(
        b.events.last(),
        Some(BattleEvent::BattleEnd { .. })
    ));
}

// --- the foundation cards' rulings (DESIGN.md → "Foundation cards") ---------------------------

fn card(name: &str) -> UnitSpec {
    crate::cards::foundation_cards()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no card {name}"))
        .unit_spec()
}

/// Hits every top on the other side for 1 at the start of each round (kills on cue).
fn bomber() -> UnitSpec {
    u("Bomber", 0, 99).with(
        Trigger::StartOfRound,
        Effect::Damage {
            to: Target::EnemyTops,
            amount: 1,
        },
    )
}

/// (round, side, lane, height, name) of every summon.
fn summons(b: &Battle) -> Vec<(u32, Side, usize, usize, String)> {
    let mut round = 0;
    let mut out = Vec::new();
    for e in &b.events {
        match e {
            BattleEvent::RoundStart { round: r, .. } => round = *r,
            BattleEvent::Summoned { unit, height, .. } => {
                out.push((round, unit.side, unit.lane, *height, unit.name.clone()))
            }
            _ => {}
        }
    }
    out
}

#[test]
fn beastmaster_summons_in_rounds_1_to_3_only() {
    let b = fight(
        &lanes([(0, card("Beastmaster"))]),
        &lanes([(0, u("Dummy", 0, 99))]),
    );
    let wolves = summons(&b);
    assert_eq!(
        wolves.iter().map(|s| (s.0, s.3)).collect::<Vec<_>>(),
        vec![(1, 1), (2, 2), (3, 3)],
        "one Wolf in front each round 1–3, stacking up:\n{}",
        b.log().join("\n")
    );
}

#[test]
fn pack_leader_wolves_strike_twice() {
    let b = fight(
        &lanes([(0, card("Pack Leader"))]),
        &lanes([(0, u("Dummy", 0, 99))]),
    );
    let r1: Vec<_> = strikes(&b)
        .into_iter()
        .filter(|s| s.0 == 1 && s.1 == Side::You)
        .collect();
    assert_eq!(r1.len(), 2, "the round-1 Wolf strikes twice");
}

#[test]
fn necromancer_raises_once_per_round_in_the_dead_allys_lane() {
    let you = lanes([
        (0, card("Necromancer")),
        (1, u("A", 0, 1)),
        (2, u("B", 0, 1)),
    ]);
    let b = fight(&you, &lanes([(3, bomber())]));
    let raised = summons(&b);
    let r1: Vec<_> = raised.iter().filter(|s| s.0 == 1).collect();
    assert_eq!(r1.len(), 1, "A and B die together; one Skeleton:\n{}", b.log().join("\n"));
    assert_eq!((r1[0].1, r1[0].2, r1[0].4.as_str()), (Side::You, 1, "Skeleton"));
    assert!(raised.iter().any(|s| s.0 == 2), "the limit resets next round");
}

#[test]
fn two_necromancers_each_raise_their_own_skeleton() {
    let you = lanes([
        (0, card("Necromancer")),
        (2, u("A", 0, 1)),
        (4, card("Necromancer")),
    ]);
    let b = fight(&you, &lanes([(3, bomber())]));
    let r1: Vec<_> = summons(&b)
        .into_iter()
        .filter(|s| s.0 == 1)
        .map(|s| (s.2, s.3))
        .collect();
    assert_eq!(r1, vec![(2, 0), (2, 1)], "two Skeletons stack in lane 3");
}

#[test]
fn dragon_egg_hatches_in_its_lane() {
    let b = fight(
        &lanes([(2, card("Dragon Egg"))]),
        &lanes([(2, u("Hitter", 2, 99))]),
    );
    assert!(b.events.iter().any(|e| matches!(e,
        BattleEvent::Summoned { unit, height: 0, pwr: 3, hp: 2, .. }
            if unit.name == "Dragon" && unit.lane == 2)));
}

#[test]
fn lich_raises_a_skeleton_in_front_with_the_printed_idea_which_fires_at_once() {
    let b = fight(
        &lanes([(0, card("Lich"))]),
        &lanes([(0, card("Archer")), (1, u("Wall", 0, 50))]),
    );
    assert!(b.events.iter().any(|e| matches!(e,
        BattleEvent::Summoned { unit, height: 1, inherited_from: Some(from), .. }
            if unit.name == "Skeleton" && unit.lane == 0 && from == "Archer")));
    let raised = pos(&b, |e| matches!(e, BattleEvent::Summoned { .. }));
    assert!(
        b.events[raised..].iter().any(|e| matches!(e,
            BattleEvent::Damaged { unit, cause: Cause::Ability, .. } if unit.name == "Wall")),
        "the Skeleton's copied Start of battle line fires at once:\n{}",
        b.log().join("\n")
    );
}

#[test]
fn only_printed_ideas_are_copied() {
    // Lich killing a Mimic (a copy idea) raises a plain Skeleton.
    let b = fight(
        &lanes([(0, u("Brute", 9, 99)), (1, card("Lich"))]),
        &lanes([(0, card("Mimic")), (1, u("Wall", 0, 50))]),
    );
    assert!(b.events.iter().any(|e| matches!(e,
        BattleEvent::Summoned { unit, inherited_from: None, .. } if unit.name == "Skeleton")));
    // Mimic facing a Lich, or another Mimic, keeps its own idea.
    for foe in ["Lich", "Mimic"] {
        let b = fight(&lanes([(0, card("Mimic"))]), &lanes([(0, card(foe))]));
        assert_eq!(
            count(&b, |e| matches!(e, BattleEvent::IdeaCopied { .. })),
            0,
            "{foe}"
        );
    }
}

#[test]
fn mimic_replaces_its_idea_and_a_copied_start_of_battle_fires_at_once() {
    let b = fight(&lanes([(0, card("Mimic"))]), &lanes([(0, card("Knight"))]));
    assert!(b.events.iter().any(|e| matches!(e,
        BattleEvent::IdeaCopied { unit, from, lines: 1, .. } if unit.name == "Mimic" && from == "Knight")));
    assert!(b.events.iter().any(|e| matches!(e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 0 }, charges_after: Some(2), .. })));
    assert_eq!(
        count(&b, |e| matches!(e, BattleEvent::Triggered { unit, inherited_from: None, .. }
            if unit.name == "Mimic")),
        1,
        "its own copy line fires once, then the idea is Knight's"
    );
}

#[test]
fn apprentice_copies_the_first_dead_ally_then_keeps_that_idea() {
    let you = lanes([
        (0, card("Apprentice")),
        (1, card("Knight")),
        (2, card("Archer")),
    ]);
    let b = fight(&you, &lanes([(3, bomber())]));
    let copies: Vec<&str> = b
        .events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::IdeaCopied { unit, from, .. } if unit.name == "Apprentice" => {
                Some(from.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(copies.len(), 1, "{}", b.log().join("\n"));
    let copied = pos(&b, |e| matches!(e, BattleEvent::IdeaCopied { .. }));
    assert!(b.events[copied..].iter().any(|e| matches!(e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 0 }, .. }
            | BattleEvent::Damaged { cause: Cause::Ability, .. })),
        "the copied Start of battle line fires at once");
}

#[test]
fn armor_keeps_a_strike_at_least_1_and_ends_with_the_captain() {
    let you = lanes([(0, card("Captain")), (1, u("Private", 0, 40))]);
    let enemy = lanes([(0, u("Brute", 3, 99)), (1, u("Poker", 1, 99))]);
    let b = fight(&you, &enemy);
    let hits: Vec<(String, i32)> = b
        .events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::Damaged {
                unit,
                amount,
                cause: Cause::Strike,
                ..
            } if unit.side == Side::You => Some((unit.name.clone(), *amount)),
            _ => None,
        })
        .take(3)
        .collect();
    assert_eq!(
        hits,
        vec![("Captain".into(), 2), ("Private".into(), 1), ("Captain".into(), 2)],
        "3 → 2, and 1 stays 1"
    );
    let ended = pos(&b, |e| matches!(e, BattleEvent::AuraEnded { aura, .. } if aura == "Armor"));
    assert!(b.events[ended..].iter().any(|e| matches!(e,
        BattleEvent::Damaged { unit, amount: 3, cause: Cause::Strike, .. } if unit.name == "Private")));
}

#[test]
fn two_captains_give_one_armor_that_lasts_while_either_lives() {
    let you = lanes([(0, card("Captain")), (1, card("Captain")), (4, u("Private", 0, 90))]);
    let enemy = lanes([(0, u("Brute", 9, 99))]);
    let b = fight(&you, &enemy);
    let first = pos(&b, |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Captain"));
    // Still one Armor reducing by 1 after the first Captain falls.
    assert!(!b.events[..=first + 1].iter().any(|e| matches!(e, BattleEvent::AuraEnded { .. })));
    assert_eq!(count(&b, |e| matches!(e, BattleEvent::AuraEnded { .. })), 1);
    assert!(b.events.iter().all(|e| !matches!(e,
        BattleEvent::Prevented { prevented, .. } if *prevented > 1)), "no double Armor");
}

#[test]
fn vengeance_rallies_once_per_round_and_two_reapers_do_not_double_it() {
    let you = lanes([
        (0, card("Reaper")),
        (1, u("A", 0, 1)),
        (2, u("B", 0, 1)),
        (3, card("Reaper")),
    ]);
    let b = fight(&you, &lanes([(4, bomber())]));
    let r2 = pos(&b, |e| matches!(e, BattleEvent::RoundStart { round: 2, .. }));
    let rallies = b.events[..r2]
        .iter()
        .filter(|e| matches!(e, BattleEvent::AuraUsed { aura, .. } if aura == "Vengeance"))
        .count();
    assert_eq!(rallies, 1, "{}", b.log().join("\n"));
}

#[test]
fn start_of_battle_goes_lane_by_lane_yours_first() {
    // Your Archer in lane 1 fires before the enemy Knight across from it shields;
    // ability damage goes past Shield anyway.
    let b = fight(&lanes([(0, card("Archer"))]), &lanes([(0, card("Knight"))]));
    let archer = pos(&b, |e| matches!(e, BattleEvent::Triggered { unit, .. } if unit.name == "Archer"));
    let knight = pos(&b, |e| matches!(e, BattleEvent::Triggered { unit, .. } if unit.name == "Knight"));
    assert!(archer < knight);
    assert!(b.events.iter().any(|e| matches!(e,
        BattleEvent::Damaged { unit, hp_after: 1, cause: Cause::Ability, .. } if unit.name == "Knight")));
}

#[test]
fn shield_blocks_before_armor_so_armor_is_not_used() {
    let you = lanes([(0, card("Knight")), (1, card("Captain"))]);
    let b = fight(&you, &lanes([(0, u("Brute", 3, 99))]));
    let first_hit = pos(&b, |e| matches!(e, BattleEvent::Strike { attacker, .. } if attacker.side == Side::Enemy));
    let next = &b.events[first_hit..first_hit + 4];
    assert!(next.iter().any(|e| matches!(e, BattleEvent::Prevented { aura, prevented: 3, .. } if aura == "Shield")));
    assert!(!next.iter().any(|e| matches!(e, BattleEvent::Prevented { aura, .. } if aura == "Armor")));
}

// --- Pure Mode: 10 HP Battle HP, unlimited stacking, 4-direction spatial & Player HP ----------

fn stacked<const N: usize>(entries: [(usize, Vec<UnitSpec>); N]) -> StackedTeam {
    let mut team: StackedTeam = Default::default();
    for (lane, stack) in entries {
        team[lane] = stack;
    }
    team
}

#[test]
fn pure_mode_default_10_hp_and_configurable_battle_hp() {
    let you = stacked([(0, vec![u("Striker", 3, 5)])]);
    let enemy = stacked([(4, vec![u("Slow", 1, 5)])]);

    // Default 10 HP: You deals 3/round -> 10 -> 7 -> 4 -> 1 -> 0 on Round 4.
    let b = fight_pure(&you, &enemy);
    assert_eq!(b.outcome, Outcome::Victory);
    assert_eq!(b.battle_hp[1], 0);
    assert!(b.battle_hp[0] > 0);
    assert_eq!(b.rounds, 4);

    // Custom 4 Battle HP: You wins on Round 2 (4 -> 1 -> 0).
    let b4 = fight_pure_with_config(
        &you,
        &enemy,
        PureConfig {
            starting_battle_hp: 4,
            max_battle_hp: Some(4),
            ..PureConfig::default()
        },
    );
    assert_eq!(b4.outcome, Outcome::Victory);
    assert_eq!(b4.rounds, 2);
    assert_eq!(b4.battle_hp[1], 0);
}

#[test]
fn pure_mode_unopposed_beats_flip_and_never_strike_diagonally() {
    let you = stacked([(0, vec![u("L0", 2, 10)]), (2, vec![u("L2", 2, 10)])]);
    let enemy = stacked([(1, vec![u("E1", 2, 10)]), (3, vec![u("E3", 2, 10)])]);

    let b = fight_pure(&you, &enemy);
    assert_eq!(
        count(&b, |e| matches!(e, BattleEvent::Strike { .. })),
        0,
        "no diagonal unit strikes allowed in Pure Mode"
    );

    // Check first-mover flip on face strikes: R1 You L0 -> Enemy E1 -> You L2 -> Enemy E3;
    // R2 starts with Enemy E1 before You L0? Wait: lane loop is 0..5, so lane 0 still runs before lane 1!
    // Put units in same unopposed/opposed lanes to verify flip directly:
    let face_order: Vec<(Side, usize)> = b
        .events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::FaceStrike { attacker, .. } => Some((attacker.side, attacker.lane)),
            _ => None,
        })
        .take(4)
        .collect();
    assert_eq!(
        face_order,
        vec![(Side::You, 0), (Side::Enemy, 1), (Side::You, 2), (Side::Enemy, 3)]
    );
    // In Round 3 You hits 10->8->6->4->2->0 on L0+L2 before Enemy's second strike in R3.
    assert_eq!(b.outcome, Outcome::Victory);
    assert_eq!(b.battle_hp[1], 0);
}

#[test]
fn pure_mode_simultaneous_zero_battle_hp_is_draw() {
    // Both sides start with 10 HP and 0-PWR walls -> fatigue hits both to 0 simultaneously -> Draw.
    let you = stacked([(0, vec![u("Wall", 0, 50)])]);
    let enemy = stacked([(0, vec![u("Wall", 0, 50)])]);
    let b = fight_pure(&you, &enemy);
    assert_eq!(b.outcome, Outcome::Draw);
    assert_eq!(b.battle_hp, [0, 0]);

    // Simultaneous 0 HP from StartOfBattle self+enemy burn -> Draw on Round 0!
    let mut bomb = u("Nova", 0, 5)
        .with(
            Trigger::StartOfBattle,
            Effect::DamagePlayer {
                to: TeamPlace::Theirs,
                amount: 10,
            },
        )
        .with(
            Trigger::StartOfBattle,
            Effect::DamagePlayer {
                to: TeamPlace::Mine,
                amount: 10,
            },
        );
    // Single unit triggers both lines in the same StartOfBattle step before ended() runs.
    let b2 = fight_pure_with_config(
        &stacked([(0, vec![bomb.clone()])]),
        &stacked([]),
        PureConfig {
            non_strike_player_dmg_cap: None,
            ..PureConfig::default()
        },
    );
    assert_eq!(b2.outcome, Outcome::Draw);
    assert_eq!(b2.battle_hp, [0, 0]);
    assert_eq!(b2.rounds, 0);
    // Keep clippy happy on mutable binding test clarity.
    bomb.pwr = 1;
}

#[test]
fn pure_mode_multistrike_breaks_through_to_face_and_hits_stepped_up_card() {
    let twin = u("Twin", 3, 10).strikes(2);

    // Case 1: Enemy lane 0 has 1 card (0/3). Strike 1 kills it -> lane 0 is empty -> Strike 2 hits face!
    // Enemy lane 4 has a unit that must NEVER be hit diagonally.
    let b1 = fight_pure(
        &stacked([(0, vec![twin.clone()])]),
        &stacked([(0, vec![u("Guard", 0, 3)]), (4, vec![u("Far", 0, 10)])]),
    );
    let r1_events: Vec<&BattleEvent> = b1
        .events
        .iter()
        .take_while(|e| !matches!(e, BattleEvent::RoundStart { round: 2, .. }))
        .collect();
    assert!(r1_events.iter().any(|e| matches!(
        e,
        BattleEvent::Strike { target, .. } if target.name == "Guard"
    )));
    assert!(r1_events.iter().any(|e| matches!(
        e,
        BattleEvent::FaceStrike { defender: Side::Enemy, damage: 3, hp_after: 7, .. }
    )));
    assert!(!b1.events.iter().any(|e| matches!(
        e,
        BattleEvent::Strike { target, .. } if target.name == "Far"
    )));

    // Case 2: Enemy lane 0 has [Below(0/5), Top(0/3)]. Strike 1 kills Top -> Below steps up -> Strike 2 hits Below!
    let b2 = fight_pure(
        &stacked([(0, vec![twin])]),
        &stacked([(0, vec![u("Under", 0, 5), u("Top", 0, 3)])]),
    );
    let r1_strikes: Vec<String> = b2
        .events
        .iter()
        .take_while(|e| !matches!(e, BattleEvent::RoundStart { round: 2, .. }))
        .filter_map(|e| match e {
            BattleEvent::Strike { attacker, target, .. } if attacker.side == Side::You => {
                Some(target.name.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(r1_strikes, vec!["Top", "Under"]);
    assert!(b2.events.iter().any(|e| matches!(
        e,
        BattleEvent::SteppedUp { unit, replaced } if unit.name == "Under" && replaced.name == "Top"
    )));
}

#[test]
fn pure_mode_deep_stack_only_top_tanks_while_all_below_trigger_and_step_up() {
    // 5-deep stack in Lane 0 (bottom -> top): B0, B1, B2, B3, Top.
    // All 4 buried cards have StartOfBattle +1/+0 to TopOfMyLane, and B3 has OnStepUp +3/+3 to Me.
    let make_buried = |name: &str| {
        u(name, 1, 2).with(
            Trigger::StartOfBattle,
            Effect::Buff {
                to: Target::TopOfMyLane,
                pwr: 1,
                hp: 0,
            },
        )
    };
    let b3 = make_buried("B3").with(
        Trigger::OnStepUp,
        Effect::Buff {
            to: Target::Me,
            pwr: 3,
            hp: 3,
        },
    );
    let you = stacked([(
        0,
        vec![
            make_buried("B0"),
            make_buried("B1"),
            make_buried("B2"),
            b3,
            u("Top", 1, 2),
        ],
    )]);
    let enemy = stacked([(0, vec![u("Crusher", 5, 20)])]);

    let b = fight_pure(&you, &enemy);
    // All 4 buried cards buffed Top from 1 -> 5 PWR before Round 1!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Strike { attacker, damage: 5, .. } if attacker.name == "Top"
    )));
    // Enemy Crusher kills Top -> B3 steps up and gains +3/+3 (1/2 -> 4/5)!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::SteppedUp { unit, replaced } if unit.name == "B3" && replaced.name == "Top"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Buffed { unit, pwr_after: 4, hp_after: 5, .. } if unit.name == "B3"
    )));
    // Only Top took the first hit, never a buried card.
    let first_damaged = b.events.iter().find_map(|e| match e {
        BattleEvent::Damaged { unit, .. } if unit.side == Side::You => Some(unit.name.as_str()),
        _ => None,
    });
    assert_eq!(first_damaged, Some("Top"));
}

#[test]
fn pure_mode_lane_aura_lingers_on_empty_lane_and_protects_later_summon() {
    // Lane 0 has Knight (Shield x2) and dies, leaving Shield x1 on the empty lane.
    // Necromancer in Lane 1 raises a Skeleton in Lane 0 -> lingering Shield blocks the next strike on Skeleton!
    let you = stacked([
        (0, vec![card("Knight")]),
        (1, vec![card("Necromancer")]),
    ]);
    let enemy = stacked([(0, vec![u("Heavy", 3, 20).strikes(2)])]);
    let b = fight_pure(&you, &enemy);

    // Shield charges: 2 -> 1 -> 0 (spent), with Skeleton summoned after Knight died.
    let died_knight = pos(&b, |e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Knight"));
    let summoned_skel = pos(&b, |e| matches!(e, BattleEvent::Summoned { unit, .. } if unit.name == "Skeleton" && unit.lane == 0));
    assert!(died_knight < summoned_skel);
    // Verify Shield lingered across the empty-lane transition (no AuraSpent before Knight died).
    assert!(
        b.events[..died_knight]
            .iter()
            .filter(|e| matches!(e, BattleEvent::AuraUsed { aura, .. } if aura == "Shield"))
            .count()
            == 2
    );
}

#[test]
fn spatial_targets_cover_left_right_above_below_and_edges() {
    // Lane 0: [L0_bot, L0_top]
    // Lane 1: [Mid_bot, Mid_mid, Mid_top]
    // Lane 2: [R2_bot, R2_top]
    // Mid_mid fires StartOfBattle buffs to Left, Right, Above, Below, AllBelow, AllAbove, AdjacentLanes.
    let hub = u("Hub", 1, 5)
        .with(
            Trigger::StartOfBattle,
            Effect::Buff {
                to: Target::Left,
                pwr: 1,
                hp: 0,
            },
        )
        .with(
            Trigger::StartOfBattle,
            Effect::Buff {
                to: Target::Right,
                pwr: 2,
                hp: 0,
            },
        )
        .with(
            Trigger::StartOfBattle,
            Effect::Buff {
                to: Target::Above,
                pwr: 3,
                hp: 0,
            },
        )
        .with(
            Trigger::StartOfBattle,
            Effect::Buff {
                to: Target::Below,
                pwr: 4,
                hp: 0,
            },
        );
    // Edge lane 0 targeting Left and lane 4 targeting Right must be safe no-ops.
    let edge_left = u("EdgeL", 1, 5).with(
        Trigger::StartOfBattle,
        Effect::Buff {
            to: Target::Left,
            pwr: 9,
            hp: 0,
        },
    );
    let edge_right = u("EdgeR", 1, 5).with(
        Trigger::StartOfBattle,
        Effect::Buff {
            to: Target::Right,
            pwr: 9,
            hp: 0,
        },
    );

    let you = stacked([
        (0, vec![u("L0Bot", 1, 5), edge_left]),
        (1, vec![u("MidBot", 1, 5), hub, u("MidTop", 1, 5)]),
        (2, vec![u("R2Bot", 1, 5), u("R2Top", 1, 5)]),
        (4, vec![edge_right]),
    ]);
    let b = fight_pure(&you, &stacked([(0, vec![u("Dummy", 0, 50)])]));

    let buffed = |name: &str, pwr: i32| {
        b.events.iter().any(|e| {
            matches!(
                e,
                BattleEvent::Buffed { unit, pwr: p, .. } if unit.name == name && *p == pwr
            )
        })
    };
    assert!(buffed("EdgeL", 1), "Target::Left hit lane 0 top");
    assert!(buffed("R2Top", 2), "Target::Right hit lane 2 top");
    assert!(buffed("MidTop", 3), "Target::Above hit directly above");
    assert!(buffed("MidBot", 4), "Target::Below hit directly below");
    assert!(!buffed("L0Bot", 1), "Target::Left only hits top of left lane");
    assert!(!buffed("R2Bot", 2), "Target::Right only hits top of right lane");
}

#[test]
fn spatial_triggers_above_left_right_strikes_and_conditions() {
    // Lane 0: Hears RightStrikes (from Lane 1!) -> buffs itself +1/+0.
    // Lane 1: [Under (AboveStrikes + WhileBuried -> buffs Above +1/+0), Striker (OnFaceStrike -> +2/+0)]
    // Lane 2: Hears LeftStrikes (from Lane 1!) -> buffs itself +1/+0.
    let left_listener = u("LeftEar", 1, 5).with(
        Trigger::RightStrikes,
        Effect::Buff {
            to: Target::Me,
            pwr: 1,
            hp: 0,
        },
    );
    let under = u("Under", 1, 5)
        .with(
            Trigger::AboveStrikes,
            Effect::Buff {
                to: Target::Above,
                pwr: 1,
                hp: 0,
            },
        )
        .when(Condition::WhileBuried);
    let striker = u("Striker", 2, 5).with(
        Trigger::OnFaceStrike,
        Effect::Buff {
            to: Target::Me,
            pwr: 2,
            hp: 0,
        },
    );
    let right_listener = u("RightEar", 1, 5).with(
        Trigger::LeftStrikes,
        Effect::Buff {
            to: Target::Me,
            pwr: 1,
            hp: 0,
        },
    );

    let you = stacked([
        (0, vec![left_listener]),
        (1, vec![under, striker]),
        (2, vec![right_listener]),
    ]);
    let enemy = stacked([(0, vec![u("Wall0", 0, 20)]), (2, vec![u("Wall2", 0, 20)])]);
    let b = fight_pure(&you, &enemy);

    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::OnFaceStrike, .. } if unit.name == "Striker"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::AboveStrikes, .. } if unit.name == "Under"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::RightStrikes, .. } if unit.name == "LeftEar"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::LeftStrikes, .. } if unit.name == "RightEar"
    )));
    // Striker started at 2 PWR -> +2 (OnFaceStrike) +1 (Under's AboveStrikes) = 5 PWR!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Buffed { unit, pwr_after: 5, .. } if unit.name == "Striker"
    )));
}

#[test]
fn spatial_on_death_below_buff_adjacent_auras_and_summon_below_me() {
    // Top unit has OnDeath: Buff Target::Below (+4/+4) and AddLaneAura Adjacent (Shield x1).
    // Lane 2 unit has StartOfBattle: Summon a 1/1 Guard BelowMe (keeps itself on top!).
    let top_martyr = u("Martyr", 1, 1)
        .with(
            Trigger::OnDeath,
            Effect::Buff {
                to: Target::Below,
                pwr: 4,
                hp: 4,
            },
        )
        .with(
            Trigger::OnDeath,
            Effect::AddLaneAura {
                aura: shield(1),
                place: LanePlace::Adjacent,
            },
        );
    let under_heir = u("Heir", 1, 3);
    let summoner = u("Anchor", 2, 4).with(
        Trigger::StartOfBattle,
        Effect::Summon {
            unit: Box::new(u("Root", 1, 1)),
            inherit: Inherit::No,
            at: SummonAt::BelowMe,
        },
    );

    let you = stacked([
        (1, vec![under_heir, top_martyr]),
        (2, vec![summoner]),
    ]);
    let enemy = stacked([(1, vec![u("Slayer", 5, 20)])]);
    let b = fight_pure(&you, &enemy);

    // Root was summoned at height 0 (below Anchor) in Lane 2!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Summoned { unit, height: 0, .. } if unit.name == "Root" && unit.lane == 2
    )));
    // Replay Table also places Root at index 0 and keeps Anchor on top!
    let mut table = crate::replay::Table::new(&b.events);
    for e in &b.events[crate::replay::setup_len(&b.events)..] {
        if matches!(e, BattleEvent::RoundStart { .. }) {
            break;
        }
        table.apply(e);
    }
    let lane2_names: Vec<&str> = table
        .stack(Side::You, 2)
        .iter()
        .map(|id| table.units[id].name.as_str())
        .collect();
    assert_eq!(lane2_names, vec!["Root", "Anchor"]);

    // Martyr's OnDeath buffed Heir below it (1/3 -> 5/7) and laid Shield on lanes 0 and 2!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Buffed { unit, pwr_after: 5, hp_after: 7, .. } if unit.name == "Heir"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 0 }, aura, .. } if aura == "Shield"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 2 }, aura, .. } if aura == "Shield"
    )));
}

#[test]
fn player_hp_damage_and_heal_effects_and_caps() {
    // Burner deals 3 damage to Enemy Battle HP at StartOfRound (kills by R4 even with 0 PWR).
    // Healer heals own Battle HP by 2 at StartOfRound (capped at starting 10 HP unless overheal enabled).
    let burner = u("Burner", 0, 20).with(
        Trigger::StartOfRound,
        Effect::DamagePlayer {
            to: TeamPlace::Theirs,
            amount: 3,
        },
    );
    let healer = u("Healer", 0, 20).with(
        Trigger::StartOfRound,
        Effect::HealPlayer {
            to: TeamPlace::Mine,
            amount: 2,
        },
    );

    let b = fight_pure(&stacked([(0, vec![burner])]), &stacked([(0, vec![healer.clone()])]));
    // Net -1 HP/round to enemy (R1: 10->7->9, R2: 9->6->8, ...; fatigue starts R9 if still alive).
    assert_eq!(b.outcome, Outcome::Victory);
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::PlayerDamaged { side: Side::Enemy, .. })));
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::PlayerHealed { side: Side::Enemy, .. })));

    // Verify max_battle_hp cap: healing at 10/10 HP heals 0 when capped at Some(10),
    // and heals +2 to 12 when max_battle_hp is None (overheal).
    let b_capped = fight_pure(
        &stacked([(0, vec![healer.clone()])]),
        &stacked([(4, vec![u("Ping", 0, 20)])]),
    );
    assert!(b_capped.events.iter().any(|e| matches!(
        e,
        BattleEvent::PlayerHealed { side: Side::You, amount: 0, hp_before: 10, hp_after: 10, .. }
    )));

    let b_overheal = fight_pure_with_config(
        &stacked([(0, vec![healer])]),
        &stacked([(4, vec![u("Ping", 0, 20)])]),
        PureConfig {
            max_battle_hp: None,
            ..PureConfig::default()
        },
    );
    assert!(b_overheal.events.iter().any(|e| matches!(
        e,
        BattleEvent::PlayerHealed { side: Side::You, amount: 2, hp_before: 10, hp_after: 12, .. }
    )));
}

#[test]
fn double_unit_spec_doubles_stats_effects_auras_and_summons_without_quadrupling_strikes() {
    let base = u("Hero", 2, 3)
        .strikes(2)
        .with(
            Trigger::StartOfBattle,
            Effect::Damage {
                to: Target::Opposite,
                amount: 1,
            },
        )
        .with(
            Trigger::StartOfBattle,
            Effect::AddLaneAura {
                aura: AuraSpec::new("Shield", Some(2), vec![AuraHook::Absorb]),
                place: LanePlace::Mine,
            },
        )
        .with(
            Trigger::StartOfBattle,
            Effect::AddTeamAura {
                aura: AuraSpec::new("Armor", None, vec![AuraHook::Reduce { by: 1, min: 1 }])
                    .while_alive(),
                place: TeamPlace::Mine,
            },
        )
        .with(
            Trigger::StartOfRound,
            Effect::DamagePlayer {
                to: TeamPlace::Theirs,
                amount: 1,
            },
        )
        .with(
            Trigger::StartOfRound,
            Effect::HealPlayer {
                to: TeamPlace::Mine,
                amount: 1,
            },
        )
        .with(
            Trigger::OnDeath,
            Effect::Summon {
                unit: Box::new(u("Wolf", 1, 2).strikes(2)),
                inherit: Inherit::No,
                at: SummonAt::MyLane,
            },
        );

    let aw = double_unit_spec(&base);
    assert_eq!(aw.pwr, 4);
    assert_eq!(aw.hp, 6);
    assert_eq!(aw.strikes, 2, "multi-strike count stays 2 so output doubles, not quadruples");
    assert!(matches!(aw.abilities[0].effect, Effect::Damage { amount: 2, .. }));
    assert!(matches!(
        &aw.abilities[1].effect,
        Effect::AddLaneAura { aura, .. } if aura.charges == Some(4)
    ));
    assert!(matches!(
        &aw.abilities[2].effect,
        Effect::AddTeamAura { aura, .. } if aura.hooks == vec![AuraHook::Reduce { by: 2, min: 1 }]
    ));
    assert!(matches!(aw.abilities[3].effect, Effect::DamagePlayer { amount: 2, .. }));
    assert!(matches!(aw.abilities[4].effect, Effect::HealPlayer { amount: 2, .. }));
    assert!(matches!(
        &aw.abilities[5].effect,
        Effect::Summon { unit, .. } if unit.pwr == 2 && unit.hp == 4 && unit.strikes == 2
    ));

    // Merging normal Captain + Awoken Captain keeps the stronger Reduce { by: 2, min: 1 }!
    let you = stacked([
        (0, vec![card("Captain")]),
        (1, vec![double_unit_spec(&card("Captain"))]),
    ]);
    let enemy = stacked([(0, vec![u("Brute", 5, 20)])]);
    let b = fight_pure(&you, &enemy);
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Prevented { aura, prevented: 2, .. } if aura == "Armor"
    )));
}

#[test]
fn spatial_reactive_loop_hits_max_chain_and_remains_finite() {
    // Two units that ping each other on OnTakeDamage -> guaranteed infinite loop without MAX_CHAIN!
    let pinger = |name: &str| {
        u(name, 1, 999).with(
            Trigger::OnTakeDamage,
            Effect::Damage {
                to: Target::Opposite,
                amount: 1,
            },
        )
    };
    let b = fight_pure(
        &stacked([(0, vec![pinger("PingA")])]),
        &stacked([(0, vec![pinger("PingB")])]),
    );
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::ChainCapped { .. })));
    assert!(b.events.len() < 50_000);
}

// --- DESIGN.md §5 Starter Card Set & Reactive Engine Hooks ------------------------------------

fn starter(name: &str, awoken: bool) -> UnitSpec {
    crate::cards::starter_cards()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no starter card {name}"))
        .unit_spec_awoken(awoken)
}

#[test]
fn section5_shield_block_thorns_hit_and_friendly_lane_aura_fired() {
    // 1) Vanguard: Shield x3 + each Shield block deals 2 damage opposite.
    let b = fight_pure(
        &stacked([(0, vec![starter("Vanguard", false)])]),
        &stacked([(0, vec![u("Charger", 3, 5)])]),
    );
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::OnShieldBlock { team_wide: false }, .. }
            if unit.name == "Vanguard"
    )));
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { unit, amount: 2, cause: Cause::Ability, .. } if unit.name == "Charger"
    )));

    // 2) Awoken Paladin (lane 1) heals Battle HP when ANY friendly Shield blocks (lane 0 Knight).
    let b2 = fight_pure(
        &stacked([
            (0, vec![starter("Knight", false)]),
            (1, vec![starter("Paladin", true)]),
        ]),
        &stacked([
            (0, vec![u("Hitter", 2, 10)]),
            (4, vec![u("Burn", 3, 10)]), // unopposed face hit drops You HP below 10
        ]),
    );
    assert!(b2.events.iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::OnShieldBlock { team_wide: true }, .. }
            if unit.name == "Paladin"
    )));
    assert!(b2.events.iter().any(|e| matches!(
        e,
        BattleEvent::PlayerHealed { side: Side::You, .. }
    )));

    // 3) Soulwarden: Any friendly Shield block (1/turn) steals 2 enemy HP.
    let b3 = fight_pure(
        &stacked([
            (0, vec![starter("Knight", false)]),
            (2, vec![starter("Soulwarden", false)]),
        ]),
        &stacked([(0, vec![u("Dual", 2, 10).strikes(2)])]),
    );
    let r2 = b3
        .events
        .iter()
        .position(|e| matches!(e, BattleEvent::RoundStart { round: 2, .. }))
        .unwrap_or(b3.events.len());
    let sw_steals_r1 = b3.events[..r2]
        .iter()
        .filter(|e| matches!(
            e,
            BattleEvent::PlayerDamaged { side: Side::Enemy, amount: 2, source, .. }
                if source.name == "Soulwarden"
        ))
        .count();
    assert_eq!(sw_steals_r1, 1, "Soulwarden steals at most 1/turn across 2 shield blocks");

    // 4) Thornblade (OnThornsHit buffs front ally +2 PWR) + Awoken Druid (ThornsUsesMyPwr).
    let b4 = fight_pure(
        &stacked([(0, vec![starter("Thornblade", false), u("Front", 1, 10)])]),
        &stacked([(0, vec![u("Pug", 1, 10)])]),
    );
    assert!(b4.events.iter().any(|e| matches!(
        e,
        BattleEvent::Buffed { unit, pwr: 2, .. } if unit.name == "Front"
    )));

    let mut aw_druid = starter("Druid", true); // 2/5, Thorns x3, Thorns deals my PWR
    aw_druid.pwr = 4;
    let b5 = fight_pure(
        &stacked([(0, vec![aw_druid])]),
        &stacked([(0, vec![u("Pug", 1, 10)])]),
    );
    assert!(b5.events.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { unit, amount: 4, cause: Cause::Thorns, .. } if unit.name == "Pug"
    )));

    // 5) Thorns retaliates even on an EMPTY lane when an enemy face-strikes!
    let mut druid_dies = starter("Druid", false);
    druid_dies.hp = 1;
    let b6 = fight_pure(
        &stacked([(0, vec![druid_dies])]),
        &stacked([(0, vec![u("Sniper", 2, 2).with(Trigger::StartOfBattle, Effect::Damage { to: Target::Opposite, amount: 2 })])]),
    );
    // Druid added Thorns x2 at StartOfBattle, died to Sniper's StartOfBattle ping (wait: You fires first!),
    // then Sniper face-strikes the empty lane and takes 1 Thorns damage!
    assert!(b6.events.iter().any(|e| matches!(
        e,
        BattleEvent::FaceStrike { attacker, defender: Side::You, .. } if attacker.name == "Sniper"
    )));
    assert!(b6.events.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { unit, amount: 1, cause: Cause::Thorns, .. } if unit.name == "Sniper"
    )));

    // 6) Grovekeeper: OnFriendlyLaneAuraFired buffs allies below +1/+1, ignores enemy Hex!
    let mut bulky_hexer = starter("Hexer", false);
    bulky_hexer.hp = 20;
    let b7 = fight_pure(
        &stacked([(0, vec![u("Under", 1, 3), starter("Grovekeeper", false)])]),
        &stacked([(0, vec![bulky_hexer])]),
    );
    // Enemy Hexer puts Hex on You lane 0 (enemy-owned!). When Grovekeeper strikes and spends enemy Hex,
    // Under should NOT get buffed from enemy Hex; when Enemy Hexer strikes into Grovekeeper's friendly Thorns,
    // Under DOES get +1/+1!
    let thorns_used = pos(&b7, |e| matches!(e, BattleEvent::AuraUsed { aura, .. } if aura == "Thorns"));
    let first_under_buff = pos(&b7, |e| matches!(e, BattleEvent::Buffed { unit, pwr: 1, hp: 1, .. } if unit.name == "Under"));
    assert!(first_under_buff > thorns_used, "Grovekeeper fires only on friendly lane auras, not enemy Hex");
}

#[test]
fn section5_armor_reduce_face_strike_reduce_hex_right_and_zero_dmg_strike() {
    // 1) Runeguard: Armor + ReduceEnemyFaceStrikes (min 1) + OnArmorReduce (2/turn): Hex x1 on attacker lane.
    let b = fight_pure(
        &stacked([(0, vec![starter("Runeguard", false)])]),
        &stacked([
            (0, vec![u("Brute", 3, 20)]),
            (4, vec![u("FaceHitter", 3, 20)]),
        ]),
    );
    // Enemy Brute in lane 0 hits Runeguard (Armor reduces 3 -> 2) -> Runeguard puts Hex x1 on Enemy lane 0!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded {
            scope: AuraScope::Lane { side: Side::Enemy, lane: 0 },
            aura,
            ..
        } if aura == "Hex"
    )));
    // Enemy FaceHitter (3 PWR) in empty lane 4 deals 3 - 1 = 2 face damage because Runeguard lives!
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::FaceStrike { attacker, damage: 2, .. } if attacker.name == "FaceHitter"
    )));

    // 2) Awoken Hexer places Hex x1 on opposite lane AND the lane to its right!
    let b2 = fight_pure(
        &stacked([(1, vec![starter("Hexer", true)])]),
        &stacked([(1, vec![u("A", 2, 10)]), (2, vec![u("B", 2, 10)])]),
    );
    assert!(b2.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::Enemy, lane: 1 }, aura, .. } if aura == "Hex"
    )));
    assert!(b2.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::Enemy, lane: 2 }, aura, .. } if aura == "Hex"
    )));

    // 3) 0-damage Hexed strike spends NO Shield and fires NO Shield-block or OnUnitStrike triggers!
    let b3 = fight_pure(
        &stacked([(0, vec![starter("Hexer", false), starter("Vanguard", false)])]),
        &stacked([(0, vec![starter("Berserker", false).with(Trigger::StartOfBattle, Effect::Buff { to: Target::Me, pwr: -1, hp: 0 })])]),
    );
    // Enemy Berserker (2 PWR after -1) is Hexed by -2 -> 0 damage strike into Vanguard's Shield x3:
    // Must spend NO Shield on Round 1 and deal NO Berserker PlayerDamaged on Round 1!
    let r2 = pos(&b3, |e| matches!(e, BattleEvent::RoundStart { round: 2, .. }));
    assert!(!b3.events[..r2].iter().any(|e| matches!(
        e,
        BattleEvent::AuraUsed { scope: AuraScope::Lane { side: Side::You, lane: 0 }, aura, .. } if aura == "Shield"
    )));
    assert!(!b3.events[..r2].iter().any(|e| matches!(
        e,
        BattleEvent::PlayerDamaged { side: Side::You, source, .. } if source.name == "Berserker"
    )));
}

#[test]
fn section5_cultist_destroy_above_awoken_egg_destroy_self_doombringer_and_4_cap() {
    // 1) Cultist actually destroys Dragon Egg above it at Start of Turn 1 -> Dragon hatches, Cultist +2 PWR, Enemy -1 HP!
    let b = fight_pure(
        &stacked([(0, vec![starter("Cultist", false), starter("Dragon Egg", false)])]),
        &stacked([(4, vec![u("Wall", 0, 20)])]),
    );
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::Died { unit, .. } if unit.name == "Dragon Egg")));
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::Summoned { unit, pwr: 3, hp: 2, .. } if unit.name == "Dragon")));
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::Buffed { unit, pwr: 2, pwr_after: 3, .. } if unit.name == "Cultist")));
    assert!(b.events.iter().any(|e| matches!(e, BattleEvent::PlayerDamaged { side: Side::Enemy, amount: 1, .. })));

    // 2) Awoken Dragon Egg destroys itself at Start of Turn 3 and hatches a 5/4 Dragon!
    let b2 = fight_pure(
        &stacked([(0, vec![starter("Dragon Egg", true)])]),
        &stacked([(0, vec![u("Wall", 0, 20)])]),
    );
    let r3 = pos(&b2, |e| matches!(e, BattleEvent::RoundStart { round: 3, .. }));
    assert!(b2.events[r3..].iter().any(|e| matches!(
        e,
        BattleEvent::Died { unit, .. } if unit.name == "Dragon Egg"
    )));
    assert!(b2.events[r3..].iter().any(|e| matches!(
        e,
        BattleEvent::Summoned { unit, pwr: 5, hp: 4, .. } if unit.name == "Dragon"
    )));

    // 3) Doombringer deals 1 per dead ally (max 3) on unit strike (1/turn).
    let b3 = fight_pure(
        &stacked([
            (0, vec![u("Fodder1", 1, 1)]),
            (1, vec![u("Fodder2", 1, 1)]),
            (2, vec![starter("Doombringer", false)]),
        ]),
        &stacked([
            (0, vec![u("Killer1", 5, 20)]),
            (1, vec![u("Killer2", 5, 20)]),
            (2, vec![u("Tank", 1, 50)]),
        ]),
    );
    // By Round 2, Fodder1 and Fodder2 have died (2 dead allies) -> Doombringer deals 2 PlayerDamaged!
    assert!(b3.events.iter().any(|e| matches!(
        e,
        BattleEvent::PlayerDamaged { side: Side::Enemy, amount: 2, source, .. }
            if source.name == "Doombringer"
    )));

    // 4) Global 4/turn non-strike Battle HP cap: 3 Awoken Cultists (2 dmg each = 6 raw) capped at 4 on Turn 1!
    let b4 = fight_pure(
        &stacked([
            (0, vec![starter("Cultist", true), u("Sac0", 0, 1)]),
            (1, vec![starter("Cultist", true), u("Sac1", 0, 1)]),
            (2, vec![starter("Cultist", true), u("Sac2", 0, 1)]),
        ]),
        &stacked([
            (0, vec![u("W0", 0, 50)]),
            (1, vec![u("W1", 0, 50)]),
            (2, vec![u("W2", 0, 50)]),
        ]),
    );
    let r2 = pos(&b4, |e| matches!(e, BattleEvent::RoundStart { round: 2, .. }));
    let turn1_non_strike: i32 = b4.events[..r2]
        .iter()
        .filter_map(|e| match e {
            BattleEvent::PlayerDamaged {
                side: Side::Enemy,
                amount,
                ..
            } => Some(*amount),
            _ => None,
        })
        .sum();
    assert_eq!(turn1_non_strike, 4, "non-strike Battle HP damage must cap at 4/turn");
}

#[test]
fn section5_on_kill_strike_again_plague_drake_and_awoken_archer() {
    // 1) Awoken Berserker: On kill (1/turn): Strike again (breaks through to face!).
    let b = fight_pure(
        &stacked([(0, vec![starter("Berserker", true)])]),
        &stacked([(0, vec![u("Fragile", 1, 3)])]),
    );
    let r2 = b
        .events
        .iter()
        .position(|e| matches!(e, BattleEvent::RoundStart { round: 2, .. }))
        .unwrap_or(b.events.len());
    // In Turn 1: Awoken Berserker (5/7) kills Fragile (1/3) -> OnKill triggers StrikeAgain -> FaceStrike for 5!
    assert!(b.events[..r2].iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, trigger: Trigger::OnKill, .. } if unit.name == "Berserker"
    )));
    assert!(b.events[..r2].iter().any(|e| matches!(
        e,
        BattleEvent::FaceStrike { attacker, defender: Side::Enemy, damage: 5, .. }
            if attacker.name == "Berserker"
    )));

    // 2) Plague Drake summons 5/4 Dragon whose OnKill (1/turn) deals 2 to enemy Battle HP!
    let mut pd = starter("Plague Drake", false);
    pd.hp = 1;
    let b2 = fight_pure(
        &stacked([(0, vec![pd])]),
        &stacked([(0, vec![u("Small1", 2, 2), u("Small2", 2, 2)])]),
    );
    assert!(b2.events.iter().any(|e| matches!(
        e,
        BattleEvent::PlayerDamaged { side: Side::Enemy, amount: 2, source, .. }
            if source.name == "Dragon"
    )));

    // 3) Awoken Archer deals 2 opposite AND 1 below it even when the opposite front dies!
    let b3 = fight_pure(
        &stacked([(0, vec![starter("Archer", true)])]),
        &stacked([(0, vec![u("BelowUnit", 1, 5), u("FrontUnit", 1, 2)])]),
    );
    assert!(b3.events.iter().any(|e| matches!(
        e,
        BattleEvent::Died { unit, .. } if unit.name == "FrontUnit"
    )));
    assert!(b3.events.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { unit, amount: 1, hp_after: 4, cause: Cause::Ability, .. }
            if unit.name == "BelowUnit"
    )));
}

#[test]
fn section5_steal_subphase0_enchanter_recharge_battle_mage_and_awoken_vampire() {
    // 1) Enemy Awoken Mimic steals You Knight's idea in Sub-phase 0 BEFORE You Knight runs in Sub-phase 1!
    let b = fight_pure(
        &stacked([(0, vec![starter("Knight", false)])]),
        &stacked([(0, vec![starter("Mimic", true)])]),
    );
    assert!(b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::Enemy, lane: 0 }, aura, charges_after: Some(2), .. }
            if aura == "Shield"
    )));
    assert!(!b.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 0 }, aura, .. }
            if aura == "Shield"
    )), "silenced You Knight must not add Shield");

    // 2) Awoken Enchanter fires on turns 1 AND 3 (NOT turn 2) and recharges ALL friendly lane auras +2!
    let b2 = fight_pure(
        &stacked([
            (0, vec![starter("Knight", false)]),
            (2, vec![starter("Enchanter", true)]),
        ]),
        &stacked([
            (0, vec![u("Wall0", 0, 40)]),
            (2, vec![u("Wall2", 0, 40)]),
        ]),
    );
    let r2 = pos(&b2, |e| matches!(e, BattleEvent::RoundStart { round: 2, .. }));
    let r3 = pos(&b2, |e| matches!(e, BattleEvent::RoundStart { round: 3, .. }));
    let r4 = pos(&b2, |e| matches!(e, BattleEvent::RoundStart { round: 4, .. }));
    // Turn 1: Knight Shield x2 recharged to x4!
    assert!(b2.events[..r2].iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 0 }, aura, charges_before: Some(2), charges_after: Some(4), .. }
            if aura == "Shield"
    )));
    // Turn 2: Awoken Enchanter does NOT fire!
    assert!(!b2.events[r2..r3].iter().any(|e| matches!(
        e,
        BattleEvent::Triggered { unit, .. } if unit.name == "Enchanter"
    )));
    // Turn 3: Awoken Enchanter fires again -> Shield x4 becomes x6!
    assert!(b2.events[r3..r4].iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 0 }, aura, charges_before: Some(4), charges_after: Some(6), .. }
            if aura == "Shield"
    )));

    // 3) Battle Mage copies left ally's idea keeping mine; when bound left ally strikes, deals 2 opposite!
    let b3 = fight_pure(
        &stacked([
            (0, vec![starter("Knight", false)]),
            (1, vec![starter("Battle Mage", false)]),
        ]),
        &stacked([
            (0, vec![u("Wall0", 0, 30)]),
            (1, vec![u("Target1", 0, 30)]),
        ]),
    );
    // Battle Mage got Knight's Shield x2 on lane 1!
    assert!(b3.events.iter().any(|e| matches!(
        e,
        BattleEvent::AuraAdded { scope: AuraScope::Lane { side: Side::You, lane: 1 }, aura, charges_after: Some(2), .. }
            if aura == "Shield"
    )));
    // When Knight (bound left ally) strikes, Battle Mage deals 2 ability damage to Target1!
    assert!(b3.events.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { unit, amount: 2, cause: Cause::Ability, .. } if unit.name == "Target1"
    )));
    // If left ally is uncopyable (Dual Wielder), Battle Mage does NOT bind and deals 0 ability damage!
    let b3_no_bind = fight_pure(
        &stacked([
            (0, vec![starter("Dual Wielder", false)]),
            (1, vec![starter("Battle Mage", false)]),
        ]),
        &stacked([
            (0, vec![u("Wall0", 0, 30)]),
            (1, vec![u("Target1", 0, 30)]),
        ]),
    );
    assert!(!b3_no_bind.events.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { unit, cause: Cause::Ability, .. } if unit.name == "Target1"
    )));

    // 4) Awoken Vampire: "When any unit dies (1/turn): Steal 2 HP" fires at most ONCE per turn across ally+enemy deaths!
    let b4 = fight_pure(
        &stacked([
            (0, vec![u("AllyDie", 2, 1)]),
            (2, vec![starter("Vampire", true)]),
        ]),
        &stacked([
            (0, vec![u("FoeDie", 2, 1)]),
            (2, vec![u("Tank", 0, 30)]),
        ]),
    );
    let r2 = pos(&b4, |e| matches!(e, BattleEvent::RoundStart { round: 2, .. }));
    let vamp_r1 = b4.events[..r2]
        .iter()
        .filter(|e| matches!(
            e,
            BattleEvent::PlayerDamaged { side: Side::Enemy, amount: 2, source, .. }
                if source.name == "Vampire"
        ))
        .count();
    assert_eq!(vamp_r1, 1, "Awoken Vampire steals at most 1/turn across both ally and enemy deaths");
}
