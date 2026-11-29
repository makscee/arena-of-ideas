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
        BattleEvent::IdeaCopied { unit, from, lines: 1 } if unit.name == "Mirror" && from == "Aegis"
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
        BattleEvent::IdeaCopied { unit, from, lines: 1 } if unit.name == "Mimic" && from == "Knight")));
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
