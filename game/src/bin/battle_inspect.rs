//! Headless battle choreography inspector and automated invariant checker.
//!
//! Usage:
//!   cargo run --locked -p arena --bin battle_inspect -- --check
//!   cargo run --locked -p arena --bin battle_inspect -- missiles
//!   cargo run --locked -p arena --bin battle_inspect -- --2024 --json all-heroes
use arena::{
    chains::{CHAIN_PRESETS, build_chain_preset, check_chains_invariants, compile_chain_timeline, simulate_chains},
    director::{BattleConfig, BattlePreset, PRESETS},
    duel::{Creature, Teams, Unit},
    fusion::FusedUnit,
    tier_one::{self, Effect, Slot, Target, Trigger},
    timeline::{BattleTimeline, BeatKind, Ease, StrikeSpec, TextKind},
};

fn format_statuses(st: tier_one::Status) -> String {
    let parts: Vec<String> = [
        ("STR", st.strength),
        ("WK", st.weakness),
        ("VIT", st.vitality),
        ("DEC", st.decay),
        ("SHD", st.shield),
        ("EXP", st.expose),
        ("BLS", st.blessing),
        ("GRW", st.growth),
        ("THR", st.thorns),
        ("PET", st.petrify),
        ("SHP", st.siphon_hp),
        ("SOU", st.siphoned_out),
        ("PLG", st.plague),
        ("DOM", st.doom),
        ("FST", st.feast),
        ("REB", st.rebirth),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .map(|(k, n)| format!("{k}:{n}"))
    .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(","))
    }
}

fn strike_spec(mode_2024: bool) -> StrikeSpec {
    if mode_2024 {
        StrikeSpec {
            anticipation: 0.0,
            lunge: 0.20,
            lunge_ease: Ease::QuartOut,
            advance: 0.20,
            advance_ease: Ease::QuartOut,
            ..StrikeSpec::default()
        }
    } else {
        StrikeSpec::default()
    }
}

fn inspect_preset(
    preset: BattlePreset,
    cfg: BattleConfig,
    mode_2024: bool,
    as_json: bool,
    check_only: bool,
) -> Result<(), Vec<String>> {
    let teams = preset.teams();
    let counts = preset.counts();
    let rounds = tier_one::simulate(&teams, counts, preset.seed);
    let tl = BattleTimeline::compile(&teams, counts, &rounds, strike_spec(mode_2024), cfg);
    let errors = tl.check_invariants(&rounds);

    if as_json {
        let out = serde_json::json!({
            "preset": preset.slug,
            "name": preset.name,
            "mode": if mode_2024 { "2024" } else { "default" },
            "counts": counts,
            "rounds": rounds.len(),
            "total_seconds": tl.total,
            "verdict": tl.verdict(),
            "beats": tl.beats,
            "curves": tl.curves,
            "texts": tl.texts,
            "cues": tl.cues,
            "errors": errors,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
    } else if !check_only {
        println!(
            "=== {} ({}, {}v{}, {:.2}s, {} rounds, {} beats) ===",
            preset.name,
            if mode_2024 { "2024 strike" } else { "default strike" },
            counts[0],
            counts[1],
            tl.total,
            rounds.len(),
            tl.beats.len()
        );
        for beat in &tl.beats {
            let curves = tl.sample_curves(beat.focus);
            let texts = tl.sample_texts(beat.focus);
            let mut units = Vec::new();
            for side in 0..2 {
                for (slot, unit) in teams[side].iter().enumerate().take(counts[side]) {
                    let s = tl.sample_unit(side, slot, beat.focus);
                    let hero = unit
                        .hero
                        .as_ref()
                        .map_or_else(|| "Plain".to_string(), |h| h.name());
                    let st = s.state.stats();
                    let status_str = format_statuses(s.state.status);
                    let state_tag = if !s.visible {
                        "gone".to_string()
                    } else if s.dissolve > 0.01 {
                        format!("dissolve:{:.0}%", s.dissolve * 100.0)
                    } else if !s.alive {
                        "dying".to_string()
                    } else {
                        format!("{}/{}{}", st.power, st.health, status_str)
                    };
                    units.push(format!("{}{}({hero}):{state_tag}", ["L", "R"][side], slot + 1));
                }
            }
            println!(
                "  [{:02}] {:>5.2}..{:>5.2}s (focus {:>5.2}s) {:<24} | fx={} txt={}",
                beat.index,
                beat.start,
                beat.end,
                beat.focus,
                beat.label,
                curves.len(),
                texts.len()
            );
            println!("       {}", units.join("  "));
            if !curves.is_empty() {
                let desc: Vec<String> = curves
                    .iter()
                    .map(|c| {
                        let fmt_slot = |Slot(s, i)| format!("{}{}", ["L", "R"][s], i + 1);
                        format!(
                            "{:?} {}->{} (u={:.2}..{:.2})",
                            c.style,
                            fmt_slot(c.from),
                            fmt_slot(c.to),
                            c.tail_u,
                            c.head_u
                        )
                    })
                    .collect();
                println!("       curves: {}", desc.join(" | "));
            }
        }
        println!("  Verdict: {}", tl.verdict());
        println!(
            "  Invariants: {}",
            if errors.is_empty() {
                "PASS".into()
            } else {
                format!("FAIL ({})", errors.len())
            }
        );
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_summon_and_multi_effect(cfg: BattleConfig, mode_2024: bool) -> Result<(), Vec<String>> {
    // Verify a >5-unit combat-summon + multi-effect simultaneous-beam battle:
    // Left starts with 5 units; two surviving/ally-death summoners grow Left to 7 units in Wave 0!
    let summoner_a = FusedUnit::custom(
        "SummonerA",
        Creature {
            power: 2,
            health: 5,
        },
        vec![Trigger::AfterStrike],
        vec![Target::Owner, Target::FrontAlly],
        vec![Effect::Summon {
            power: 2,
            health: 2,
        }],
    );
    let multi_caster = FusedUnit::custom(
        "TwinBeam",
        Creature {
            power: 2,
            health: 4,
        },
        vec![Trigger::AfterStrike],
        vec![Target::FrontEnemy],
        vec![Effect::Weakness(1), Effect::MagicMissile(1)],
    );
    let teams: Teams = [
        vec![
            Unit::from_fused(0, summoner_a),
            Unit::from_hero(1, tier_one::hero("Fighter")),
            Unit::from_hero(2, tier_one::hero("Apostate")),
            Unit::from_hero(3, tier_one::hero("Syren")),
            Unit::from_hero(4, tier_one::hero("Prepper")),
        ],
        vec![
            Unit::from_fused(0, multi_caster),
            Unit::from_hero(1, tier_one::hero("Sensor")),
            Unit::from_hero(2, tier_one::hero("Apostate")),
            Unit::from_hero(3, tier_one::hero("Caster")),
            Unit::from_hero(4, tier_one::hero("Prepper")),
        ],
    ];
    let counts = [5, 5];
    let rounds = tier_one::simulate(&teams, counts, 0);
    let tl = BattleTimeline::compile(&teams, counts, &rounds, strike_spec(mode_2024), cfg);
    let mut errors = tl.check_invariants(&rounds);
    if tl.max_counts[0] <= 5 {
        errors.push(format!(
            "Summon check expected Left max_counts > 5, got {}",
            tl.max_counts[0]
        ));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_tier2_mechanics(cfg: BattleConfig, mode_2024: bool) -> Result<(), Vec<String>> {
    // Exercise every new Tier 2+ orthogonal selector, effect, summon template,
    // Thorns retaliation, Petrify shatter, Mend healing, Siphon drain, Charge, Rob,
    // and negative-polarity StatusReceived (Absolver + Passer) end-to-end through
    // choreography compilation and every BattleTimeline invariant.
    let spore = FusedUnit::custom(
        "Spore",
        Creature { power: 1, health: 1 },
        vec![Trigger::Death],
        vec![Target::Owner],
        vec![Effect::SummonTreant(3)],
    );
    let victim = FusedUnit::custom(
        "Victim",
        Creature { power: 1, health: 1 },
        vec![Trigger::Death],
        vec![Target::Owner],
        vec![Effect::SummonGuardianAngel(1)],
    );
    let pathologist = FusedUnit::custom(
        "Pathologist",
        Creature { power: 2, health: 5 },
        vec![Trigger::AllyDeath],
        vec![Target::TwoDamagedAllies],
        vec![Effect::Mend(0)],
    );
    let sanctifier = FusedUnit::custom(
        "Sanctifier",
        Creature { power: 1, health: 5 },
        vec![Trigger::AllyDeath],
        vec![Target::AdjacentAllies],
        vec![Effect::Blessing(1)],
    );
    let absolver = FusedUnit::custom(
        "Absolver",
        Creature { power: 1, health: 5 },
        vec![Trigger::StatusReceived],
        vec![Target::Owner],
        vec![Effect::Blessing(2)],
    );

    let hand = FusedUnit::custom(
        "Hand",
        Creature { power: 2, health: 5 },
        vec![Trigger::AfterStrike],
        vec![Target::TriggerTarget],
        vec![Effect::Petrify(1)],
    );
    let leech = FusedUnit::custom(
        "Leech",
        Creature { power: 2, health: 4 },
        vec![Trigger::AfterStrike],
        vec![Target::TriggerTarget],
        vec![Effect::Siphon(2)],
    );
    let vixen = FusedUnit::custom(
        "Vixen",
        Creature { power: 1, health: 4 },
        vec![Trigger::AfterStrike],
        vec![Target::TwoRandomEnemies],
        vec![Effect::Weakness(2)],
    );
    let trickster = FusedUnit::custom(
        "Trickster",
        Creature { power: 2, health: 4 },
        vec![Trigger::AfterStrike],
        vec![Target::TriggerTarget],
        vec![Effect::Rob(1)],
    );
    let taser = FusedUnit::custom(
        "Taser",
        Creature { power: 2, health: 5 },
        vec![Trigger::AfterStrike],
        vec![Target::Owner],
        vec![Effect::Charge(1)],
    );
    let passer = FusedUnit::custom(
        "Passer",
        Creature { power: 1, health: 4 },
        vec![Trigger::StatusReceived],
        vec![Target::Caster],
        vec![Effect::MagicMissile(3)],
    );
    let hag = FusedUnit::custom(
        "Hag",
        Creature { power: 3, health: 2 },
        vec![Trigger::Death],
        vec![Target::AllUnits],
        vec![Effect::Weakness(1)],
    );
    let mentalist = FusedUnit::custom(
        "Mentalist",
        Creature { power: 2, health: 2 },
        vec![Trigger::Death],
        vec![Target::AllUnits],
        vec![Effect::Amnesia(2)],
    );
    let folla = FusedUnit::custom(
        "Folla",
        Creature { power: 2, health: 5 },
        vec![Trigger::AfterStrike],
        vec![Target::Owner],
        vec![Effect::Growth(2)],
    );
    let fodder = FusedUnit::custom(
        "Fodder",
        Creature { power: 2, health: 5 },
        vec![Trigger::AfterStrike],
        vec![Target::RandomAlly],
        vec![Effect::Strength(2)],
    );

    let rose = FusedUnit::custom(
        "Rose",
        Creature { power: 1, health: 5 },
        vec![Trigger::AfterStrike],
        vec![Target::Owner],
        vec![Effect::Thorns(3)],
    );

    let scenarios: [(&str, Teams, u32); 2] = [
        (
            "tier2-summons-and-statuses",
            [
                vec![
                    Unit::from_fused(0, spore),
                    Unit::from_fused(1, pathologist),
                    Unit::from_fused(2, sanctifier),
                    Unit::from_fused(3, victim),
                    Unit::from_fused(4, absolver),
                ],
                vec![
                    Unit::from_fused(0, hand),
                    Unit::from_fused(1, leech),
                    Unit::from_fused(2, vixen),
                    Unit::from_fused(3, hag),
                    Unit::from_fused(4, passer),
                ],
            ],
            7,
        ),
        (
            "tier2-charge-rob-growth",
            [
                vec![
                    Unit::from_fused(0, folla),
                    Unit::from_fused(1, fodder),
                    Unit::from_fused(2, taser),
                ],
                vec![
                    Unit::from_fused(0, trickster),
                    Unit::from_fused(1, mentalist),
                    Unit::from_fused(2, rose),
                ],
            ],
            13,
        ),
    ];

    let mut errors = Vec::new();
    for (label, teams, seed) in scenarios {
        let counts = [teams[0].len(), teams[1].len()];
        let rounds = tier_one::simulate(&teams, counts, seed);
        let tl = BattleTimeline::compile(&teams, counts, &rounds, strike_spec(mode_2024), cfg);
        for err in tl.check_invariants(&rounds) {
            errors.push(format!("{label}: {err}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_expanded_93_mechanics(cfg: BattleConfig, mode_2024: bool) -> Result<(), Vec<String>> {
    // Exercise changing identities (FullCopy), Ritual sacrifice, Plague/Doom timed ticks,
    // cross-side Skeleton/Doomguard summons, Every 3 Turns, AllyUses*, Betray, and Fungoid/Sexton.
    let scenarios: [(&str, Teams, u32); 3] = [
        (
            "expanded-full-copy-seek",
            [
                vec![
                    Unit::from_hero(0, tier_one::hero("Mirror")),
                    Unit::from_hero(1, tier_one::hero("Spy")),
                    Unit::from_hero(2, tier_one::hero("Doppelganger")),
                ],
                vec![
                    Unit::from_hero(0, tier_one::hero("Fighter")),
                    Unit::from_hero(1, tier_one::hero("Sensor")),
                    Unit::from_hero(2, tier_one::hero("Digger")),
                ],
            ],
            5,
        ),
        (
            "expanded-plague-doom-ticks",
            [
                vec![
                    Unit::from_hero(0, tier_one::hero("Injector")),
                    Unit::from_hero(1, tier_one::hero("Plague_Doctor")),
                    Unit::from_hero(2, tier_one::hero("Harbinger")),
                    Unit::from_hero(3, tier_one::hero("Famine")),
                ],
                vec![
                    Unit::from_hero(0, tier_one::hero("Virus")),
                    Unit::from_hero(1, tier_one::hero("Henchman")),
                    Unit::from_hero(2, tier_one::hero("Surgeon")),
                    Unit::from_hero(3, tier_one::hero("Wizard")),
                ],
            ],
            17,
        ),
        (
            "expanded-ritual-betray-reactions",
            [
                vec![
                    Unit::from_hero(0, tier_one::hero("Deceptor")),
                    Unit::from_hero(1, tier_one::hero("Ritualist")),
                    Unit::from_hero(2, tier_one::hero("Pit")),
                    Unit::from_hero(3, tier_one::hero("Battle_Mage")),
                    Unit::from_hero(4, tier_one::hero("Balista")),
                ],
                vec![
                    Unit::from_hero(0, tier_one::hero("Apostate")),
                    Unit::from_hero(1, tier_one::hero("Inciter")),
                    Unit::from_hero(2, tier_one::hero("Fungoid")),
                    Unit::from_hero(3, tier_one::hero("Sexton")),
                    Unit::from_hero(4, tier_one::hero("Scavenger")),
                ],
            ],
            31,
        ),
    ];

    let mut errors = Vec::new();
    for (label, teams, seed) in scenarios {
        let counts = [teams[0].len(), teams[1].len()];
        let rounds = tier_one::simulate(&teams, counts, seed);
        let tl = BattleTimeline::compile(&teams, counts, &rounds, strike_spec(mode_2024), cfg);
        for err in tl.check_invariants(&rounds) {
            errors.push(format!("{label}: {err}"));
        }
        if label == "expanded-full-copy-seek" {
            let start_name = tl.hero_at(Slot(0, 0), 0.0).map(FusedUnit::name);
            let end_name = tl.hero_at(Slot(0, 0), tl.total).map(FusedUnit::name);
            if start_name.as_deref() != Some("Mirror") || end_name.as_deref() != Some("Fighter") {
                errors.push(format!(
                    "{label}: expected Mirror -> Fighter identity change across replay, got {start_name:?} -> {end_name:?}"
                ));
            }
            // Verify scrubbing backward restores Mirror cleanly.
            let back_name = tl.hero_at(Slot(0, 0), 0.0).map(FusedUnit::name);
            if back_name.as_deref() != Some("Mirror") {
                errors.push(format!(
                    "{label}: backward seek failed to restore Mirror, got {back_name:?}"
                ));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_fatigue(cfg: BattleConfig, mode_2024: bool) -> Result<(), Vec<String>> {
    // Exercise Turn-20 fatigue choreography on both 0-power deadlocks from DESIGN.md:
    // 1. Syren (1/2) behind Caster mirror -> Turn 21 Fatigue 1 (-1), Turn 22 Fatigue 2 (-4) Draw
    // 2. Spore (2/4) 0/3 Treant mirror -> Turn 21 Fatigue 1 (-1), Turn 22 Fatigue 2 (-4) Draw
    let mut syren_mirror: Teams = [
        vec![
            Unit::from_hero(0, tier_one::hero("Caster")),
            Unit::from_hero(1, tier_one::hero("Syren")),
        ],
        vec![
            Unit::from_hero(0, tier_one::hero("Caster")),
            Unit::from_hero(1, tier_one::hero("Syren")),
        ],
    ];
    for side in &mut syren_mirror {
        side[1].stats = Creature { power: 1, health: 2 };
    }

    let spore = FusedUnit::custom(
        "Spore",
        Creature { power: 2, health: 4 },
        vec![Trigger::Death],
        vec![Target::Owner],
        vec![Effect::SummonTreant(3)],
    );
    let spore_mirror: Teams = [
        vec![Unit::from_fused(0, spore.clone())],
        vec![Unit::from_fused(0, spore)],
    ];

    let mut errors = Vec::new();
    for (label, teams) in [("fatigue-syren", syren_mirror), ("fatigue-spore", spore_mirror)] {
        let counts = [teams[0].len(), teams[1].len()];
        let rounds = tier_one::simulate(&teams, counts, 0);
        let tl = BattleTimeline::compile(&teams, counts, &rounds, strike_spec(mode_2024), cfg);
        for err in tl.check_invariants(&rounds) {
            errors.push(format!("{label}: {err}"));
        }
        let has_f1 = tl
            .beats
            .iter()
            .any(|b| b.kind == BeatKind::Fatigue { level: 1 });
        let has_f2 = tl
            .beats
            .iter()
            .any(|b| b.kind == BeatKind::Fatigue { level: 2 });
        let has_text = tl
            .texts
            .iter()
            .any(|t| matches!(t.kind, TextKind::Fatigue { level: 1, amount: 1 }));
        if !has_f1 || !has_f2 || !has_text {
            errors.push(format!(
                "{label}: missing fatigue beats/text (f1={has_f1}, f2={has_f2}, txt={has_text})"
            ));
        }
        if tl.verdict() != "Both fall · Draw" {
            errors.push(format!(
                "{label}: expected Draw verdict, got '{}'",
                tl.verdict()
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn inspect_chain_preset(
    slug: &str,
    cfg: BattleConfig,
    mode_2024: bool,
    as_json: bool,
    check_only: bool,
) -> Result<(), Vec<String>> {
    let Some((teams, seed)) = build_chain_preset(slug) else {
        return Err(vec![format!("Unknown Ability Chains preset '{slug}'")]);
    };
    let log = simulate_chains(&teams, seed);
    let (render_teams, rounds, tl, report) =
        compile_chain_timeline(&teams, &log, strike_spec(mode_2024), cfg);
    let errors = check_chains_invariants(&tl, &rounds, &log);

    if as_json {
        let out = serde_json::json!({
            "preset": format!("chain:{slug}"),
            "mode": if mode_2024 { "2024" } else { "default" },
            "counts": tl.counts,
            "rounds": rounds.len(),
            "total_seconds": tl.total,
            "verdict": tl.verdict(),
            "outcome": report.outcome,
            "skeleton_summoned": report.skeleton_summoned,
            "causal_events": report.causal_events,
            "beats": tl.beats,
            "curves": tl.curves,
            "texts": tl.texts,
            "errors": errors,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
    } else if !check_only {
        println!(
            "=== chain:{slug} ({}, {}v{}, {:.2}s, {} rounds, {} beats, {} causal links) ===",
            if mode_2024 { "2024 strike" } else { "default strike" },
            tl.counts[0],
            tl.counts[1],
            tl.total,
            rounds.len(),
            tl.beats.len(),
            log.causal_trace.len()
        );
        for beat in &tl.beats {
            let curves = tl.sample_curves(beat.focus);
            let texts = tl.sample_texts(beat.focus);
            let mut units = Vec::new();
            for side in 0..2 {
                for slot in 0..tl.total_slots[side] {
                    let s = tl.sample_unit(side, slot, beat.focus);
                    let hero = tl
                        .hero_at(Slot(side, slot), beat.focus)
                        .map(FusedUnit::name)
                        .or_else(|| {
                            render_teams[side]
                                .get(slot)
                                .and_then(|u| u.hero.as_ref().map(FusedUnit::name))
                        })
                        .unwrap_or_else(|| "Summon".into());
                    let st = s.state.stats();
                    let status_str = format_statuses(s.state.status);
                    let state_tag = if !s.visible {
                        "gone".to_string()
                    } else if s.dissolve > 0.01 {
                        format!("dissolve:{:.0}%", s.dissolve * 100.0)
                    } else if !s.alive {
                        "dying".to_string()
                    } else {
                        format!("{}/{}{}", st.power, st.health, status_str)
                    };
                    units.push(format!("{}{}({hero}):{state_tag}", ["L", "R"][side], slot + 1));
                }
            }
            println!(
                "  [{:02}] {:>5.2}..{:>5.2}s (focus {:>5.2}s) {:<38} | fx={} txt={}",
                beat.index, beat.start, beat.end, beat.focus, beat.label, curves.len(), texts.len()
            );
            println!("       {}", units.join("  "));
        }
        println!("  Verdict: {} (outcome={:?})", tl.verdict(), log.outcome);
        println!(
            "  Invariants: {}",
            if errors.is_empty() {
                "PASS".into()
            } else {
                format!("FAIL ({})", errors.len())
            }
        );
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn inspect_record(name: &str, cfg: BattleConfig, classic: bool, json: bool, quiet: bool) {
    use arena_core::constellation::{playback, showcase};
    let record = showcase::record(name).expect("unknown constellation preset");
    let report = record.report();
    let flights = playback::flights(report);
    let t = playback::compile(record.teams(), report, &flights, strike_spec(classic), cfg);
    playback::check(&record, &t);
    if json {
        println!("{}", serde_json::json!({"beats": t.beats, "total": t.total, "report": report}));
    } else {
        println!("constellation:{name} · {} frames · {} events · seed {}", report.frames.len(), report.details.len(), report.replay.seed);
        if !quiet {
            for b in t.beats {
                println!("{:.3}  {}", b.focus, b.label);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut check_all = false;
    let mut as_json = false;
    let mut mode_2024 = false;
    let mut config_path: Option<String> = None;
    let mut targets: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => check_all = true,
            "--json" => as_json = true,
            "--2024" => mode_2024 = true,
            "--config" => {
                i += 1;
                config_path = args.get(i).cloned();
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: battle_inspect [--check] [--json] [--2024] [--config battle.json] [preset...]\n\
                     Constellations: constellation:shield-counter, constellation:crowd, constellation:summon, constellation:sources, constellation:return, constellation:effects, constellation:dense, constellation:historical\n\
                     Presets: {}\n\
                     Chains:  {}",
                    PRESETS.iter().map(|p| p.slug).collect::<Vec<_>>().join(", "),
                    CHAIN_PRESETS
                        .iter()
                        .map(|p| format!("chain:{}", p.slug))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                return;
            }
            other => targets.push(other.to_lowercase()),
        }
        i += 1;
    }

    let cfg = if let Some(path) = config_path {
        let src = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("Failed to read {path}: {e}");
            std::process::exit(2);
        });
        BattleConfig::from_json(&src).unwrap_or_else(|e| {
            eprintln!("Invalid battle config {path}: {e}");
            std::process::exit(2);
        })
    } else {
        BattleConfig::default()
    };

    if check_all && targets.is_empty() {
        let mut total_failures = 0;
        for m2024 in [false, true] {
            for case in ["shield-counter", "crowd", "summon", "sources", "return", "effects", "dense", "historical"] {
                inspect_record(case, cfg, m2024, false, true);
            }
            let mode = if m2024 { "2024" } else { "default" };
            for preset in PRESETS {
                match inspect_preset(preset, cfg, m2024, false, true) {
                    Ok(()) => println!("PASS  {:<12} ({mode})", preset.slug),
                    Err(errs) => {
                        total_failures += errs.len();
                        eprintln!("FAIL  {:<12} ({mode}):", preset.slug);
                        for e in errs {
                            eprintln!("  - {e}");
                        }
                    }
                }
            }
            match check_summon_and_multi_effect(cfg, m2024) {
                Ok(()) => println!("PASS  {:<12} ({mode})", "summon-7v5"),
                Err(errs) => {
                    total_failures += errs.len();
                    eprintln!("FAIL  {:<12} ({mode}):", "summon-7v5");
                    for e in errs {
                        eprintln!("  - {e}");
                    }
                }
            }
            match check_tier2_mechanics(cfg, m2024) {
                Ok(()) => println!("PASS  {:<12} ({mode})", "tier2-kit"),
                Err(errs) => {
                    total_failures += errs.len();
                    eprintln!("FAIL  {:<12} ({mode}):", "tier2-kit");
                    for e in errs {
                        eprintln!("  - {e}");
                    }
                }
            }
            match check_expanded_93_mechanics(cfg, m2024) {
                Ok(()) => println!("PASS  {:<12} ({mode})", "expanded-93"),
                Err(errs) => {
                    total_failures += errs.len();
                    eprintln!("FAIL  {:<12} ({mode}):", "expanded-93");
                    for e in errs {
                        eprintln!("  - {e}");
                    }
                }
            }
            match check_fatigue(cfg, m2024) {
                Ok(()) => println!("PASS  {:<12} ({mode})", "fatigue-t20"),
                Err(errs) => {
                    total_failures += errs.len();
                    eprintln!("FAIL  {:<12} ({mode}):", "fatigue-t20");
                    for e in errs {
                        eprintln!("  - {e}");
                    }
                }
            }
            for cp in CHAIN_PRESETS {
                match inspect_chain_preset(cp.slug, cfg, m2024, false, true) {
                    Ok(()) => println!("PASS  chain:{:<20} ({mode})", cp.slug),
                    Err(errs) => {
                        total_failures += errs.len();
                        eprintln!("FAIL  chain:{:<20} ({mode}):", cp.slug);
                        for e in errs {
                            eprintln!("  - {e}");
                        }
                    }
                }
            }
        }
        if total_failures > 0 {
            eprintln!("Invariant check failed with {total_failures} error(s).");
            std::process::exit(1);
        }
        println!(
            "All {} preset/mode timelines + {} Ability Chains timelines + 2 summon/multi-effect + 2 tier2-mechanics + 2 fatigue checks passed every choreography invariant.",
            PRESETS.len() * 2,
            CHAIN_PRESETS.len() * 2
        );
        return;
    }

    let mut failed = false;
    if targets.is_empty() {
        for preset in PRESETS {
            if let Err(errs) = inspect_preset(preset, cfg, mode_2024, as_json, false) {
                failed = true;
                for e in errs {
                    eprintln!("INVARIANT ERROR ({}): {e}", preset.slug);
                }
            }
        }
        for cp in CHAIN_PRESETS {
            if let Err(errs) = inspect_chain_preset(cp.slug, cfg, mode_2024, as_json, false) {
                failed = true;
                for e in errs {
                    eprintln!("INVARIANT ERROR (chain:{}): {e}", cp.slug);
                }
            }
        }
    } else {
        for t in &targets {
            if let Some(case) = t.strip_prefix("constellation:") {
                inspect_record(case, cfg, mode_2024, as_json, check_all);
                continue;
            }
            let chain_slug = t.strip_prefix("chain:").unwrap_or(t.as_str());
            if CHAIN_PRESETS.iter().any(|p| p.slug == chain_slug) {
                if let Err(errs) = inspect_chain_preset(chain_slug, cfg, mode_2024, as_json, false) {
                    failed = true;
                    for e in errs {
                        eprintln!("INVARIANT ERROR (chain:{chain_slug}): {e}");
                    }
                }
            } else if let Some(preset) = PRESETS
                .iter()
                .copied()
                .find(|p| p.slug == t || p.name.to_lowercase() == *t)
            {
                if let Err(errs) = inspect_preset(preset, cfg, mode_2024, as_json, false) {
                    failed = true;
                    for e in errs {
                        eprintln!("INVARIANT ERROR ({}): {e}", preset.slug);
                    }
                }
            } else {
                eprintln!(
                    "Unknown preset '{t}'. Valid: {} or chain:{{{}}}",
                    PRESETS.iter().map(|p| p.slug).collect::<Vec<_>>().join(", "),
                    CHAIN_PRESETS.iter().map(|p| p.slug).collect::<Vec<_>>().join(", ")
                );
                std::process::exit(2);
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
