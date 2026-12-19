#![cfg(not(target_arch = "wasm32"))]

use arena::{
    duel::{self, Creature},
    fusion::{FusedUnit, FusionChoice},
    sim::{
        self, SimConfig,
        engine::{BattleOutcome, par_map, run_battle},
        fusion_meta::{compute_elo_mmr, solve_nash_mwu},
        report::{ReportMeta, render_html_report},
        solver::{SolverConfig, TierBounds, solve_pool, validate_pool_constraints},
    },
    tier_one::{Effect, Hero, HeroOverride, HeroPool, Target, Trigger},
};

#[test]
fn par_map_is_deterministic_across_thread_counts() {
    let inputs: Vec<u64> = (0..257).collect();
    let seq = par_map(&inputs, 1, |i, &x| x.wrapping_mul(31).wrapping_add(i as u64));
    let par4 = par_map(&inputs, 4, |i, &x| x.wrapping_mul(31).wrapping_add(i as u64));
    let par8 = par_map(&inputs, 8, |i, &x| x.wrapping_mul(31).wrapping_add(i as u64));
    assert_eq!(seq, par4);
    assert_eq!(seq, par8);
}

#[test]
fn exact_zero_seat_swap_asymmetry_even_with_dual_rot_and_fusions() {
    let pool = HeroPool::default_pool();
    let rot = pool.get("Rot").unwrap();
    let caster = pool.get("Caster").unwrap();
    let syren = pool.get("Syren").unwrap();
    let fighter = pool.get("Fighter").unwrap();
    let cursed = pool.get("Cursed").unwrap();
    let apostate = pool.get("Apostate").unwrap();

    // Dual-Rot 5v5 with fusions on both sides: must mirror with 0% asymmetry on every seed pair.
    let f_a = FusedUnit::fuse_unrestricted(&rot.to_fused(), &caster.to_fused(), FusionChoice::ALL[0]);
    let f_b = FusedUnit::fuse_unrestricted(&syren.to_fused(), &cursed.to_fused(), FusionChoice::ALL[2]);
    let teams: duel::Teams = [
        vec![
            duel::Unit::from_hero(0, rot),
            duel::Unit::from_fused(1, f_a),
            duel::Unit::from_hero(2, fighter),
            duel::Unit::from_hero(3, apostate),
            duel::Unit::from_hero(4, caster),
        ],
        vec![
            duel::Unit::from_hero(0, rot),
            duel::Unit::from_hero(1, syren),
            duel::Unit::from_fused(2, f_b),
            duel::Unit::from_hero(3, cursed),
            duel::Unit::from_hero(4, fighter),
        ],
    ];

    for seed in 0..64u32 {
        let seeds = [seed.wrapping_mul(17) ^ 0x1234, seed.wrapping_mul(31) ^ 0x5678];
        let (stats, sym) = run_battle(&teams, seeds, true);
        assert!(sym, "seat-swap asymmetry on seed pair {seeds:?}: {stats:?}");
    }
}

#[test]
fn nash_mwu_and_elo_mmr_satisfy_game_theory_invariants() {
    // Rock-Paper-Scissors: exact symmetric Nash equilibrium is (1/3, 1/3, 1/3), exploitability ~ 0.
    let rps = vec![
        vec![0.5, 1.0, 0.0],
        vec![0.0, 0.5, 1.0],
        vec![1.0, 0.0, 0.5],
    ];
    let (nash, exploit) = solve_nash_mwu(&rps);
    assert_eq!(nash.len(), 3);
    for &p in &nash {
        assert!((p - 1.0 / 3.0).abs() < 0.03, "unexpected RPS Nash weight {p}");
    }
    assert!(exploit < 0.02, "RPS exploitability too high: {exploit}");

    let elo = compute_elo_mmr(&rps);
    for &r in &elo {
        assert!((r - 1500.0).abs() < 1.0, "symmetric RPS Elo should be ~1500, got {r}");
    }

    // Strictly transitive dominance: Strategy 0 beats 1 & 2, 1 beats 2.
    let dom = vec![
        vec![0.5, 0.9, 0.95],
        vec![0.1, 0.5, 0.85],
        vec![0.05, 0.15, 0.5],
    ];
    let (nash_d, exploit_d) = solve_nash_mwu(&dom);
    assert!(nash_d[0] > 0.90, "dominant strategy should take >90% Nash weight, got {}", nash_d[0]);
    assert!(exploit_d < 0.05, "dominant exploitability too high: {exploit_d}");
    let elo_d = compute_elo_mmr(&dom);
    assert!(elo_d[0] > elo_d[1] && elo_d[1] > elo_d[2], "Elo order wrong: {elo_d:?}");
}

#[test]
fn full_analysis_is_bit_for_bit_deterministic_across_runs_and_threads() {
    let pool = HeroPool::default_pool();
    let mut cfg = SimConfig::quick(424242);
    cfg.team_samples = 90;
    cfg.fusion_max_pairs = 45;
    cfg.fusion_team_trials = 6;
    cfg.meta_pop_size = 10;
    cfg.meta_generations = 3;
    cfg.sensitivity_samples = 48;
    cfg.position_samples = 36;
    cfg.verify_seat_swap = true;

    let snap_t1 = sim::run_full_analysis(pool, &[], &cfg, 1).unwrap();
    let snap_t4 = sim::run_full_analysis(pool, &[], &cfg, 4).unwrap();

    assert_eq!(snap_t1.baseline.telemetry.seat_swap_asymmetries, 0);
    assert!(snap_t1.baseline.telemetry.seat_swap_checks > 500);
    assert_eq!(snap_t1.baseline.fusion_stress.outcomes_evaluated, 45 * 6);
    assert_eq!(
        snap_t1.baseline.fusion_stress.exhaustive,
        pool.heroes().len() * (pool.heroes().len() + 1) / 2 <= 45
    );

    let json_1 = serde_json::to_string_pretty(&snap_t1).unwrap();
    let json_4 = serde_json::to_string_pretty(&snap_t4).unwrap();
    assert_eq!(
        json_1, json_4,
        "1-thread and 4-thread JSON snapshots must be byte-for-byte identical"
    );

    // HTML report has required skills/report markers and zero ts.net links.
    let html = render_html_report(&snap_t1, &ReportMeta::default());
    assert!(html.contains("<!-- first-screen -->"));
    assert!(html.contains("<!-- /first-screen -->"));
    assert!(html.contains("You:"));
    assert!(!html.contains(".ts.net"));
}

#[test]
fn solver_enforces_tier1_and_tier2_design_constraints_and_is_reproducible() {
    // Build a small mixed-tier pool including a Tier-2+ Summon hero and a DamageReceived hero.
    let mut heroes = HeroPool::default_pool().heroes()[..6].to_vec();
    heroes.push(Hero {
        name: "Caller".into(),
        tier: 2,
        house: "Summoners".into(),
        stats: Creature { power: 2, health: 5 },
        trigger: Trigger::AfterStrike,
        target: Target::Owner,
        effect: Effect::Summon { power: 1, health: 2 },
        visual: None,
    });
    heroes.push(Hero {
        name: "Thorns".into(),
        tier: 2,
        house: "Paladins".into(),
        stats: Creature { power: 2, health: 5 },
        trigger: Trigger::DamageReceived,
        target: Target::Caster,
        effect: Effect::Weakness(1),
        visual: None,
    });
    let pool = HeroPool::from_heroes(heroes).unwrap();
    assert_eq!(pool.get("Caller").unwrap().min_legal_tier(), 2);
    assert_eq!(pool.get("Thorns").unwrap().min_legal_tier(), 2);
    assert_eq!(pool.get("Fighter").unwrap().min_legal_tier(), 1);

    let solver_cfg = SolverConfig {
        iterations: 4,
        lock_tiers: false,
        tier_bounds: TierBounds::DEFAULTS,
    };

    let (tuned_a, rep_a) = solve_pool(&pool, &solver_cfg, 777, 2).unwrap();
    let (tuned_b, rep_b) = solve_pool(&pool, &solver_cfg, 777, 4).unwrap();

    // Reproducible across thread counts.
    assert_eq!(tuned_a, tuned_b);
    assert_eq!(rep_a.tuned_pool_json, rep_b.tuned_pool_json);

    // Every constraint strictly honored: Caller & Thorns never demoted to Tier 1, all stats in tier bounds.
    validate_pool_constraints(&tuned_a, &TierBounds::DEFAULTS).unwrap();
    assert!(tuned_a.get("Caller").unwrap().tier >= 2);
    assert!(tuned_a.get("Thorns").unwrap().tier >= 2);

    // Tuned JSON round-trips cleanly through HeroPool::from_json.
    let parsed = HeroPool::from_json(&rep_a.tuned_pool_json).unwrap();
    assert_eq!(parsed, tuned_a);
}

#[test]
fn overrides_and_turn_20_fatigue_deadlock_resolution_work() {
    let pool = HeroPool::default_pool();
    let ov = vec![HeroOverride {
        name: "Syren".into(),
        power: Some(1),
        health: Some(2),
        tier: None,
    }];
    let overridden = pool.with_overrides(&ov).unwrap();
    assert_eq!(overridden.get("Syren").unwrap().stats, Creature { power: 1, health: 2 });

    // Classic DESIGN.md 0-power standoff: [Caster, Syren(1/2)] vs [Caster, Syren(1/2)].
    // Turn-20 fatigue resolves it cleanly on Turn 22 (dmg 1 then dmg 4 -> Draw) with 0% asymmetry.
    let caster = overridden.get("Caster").unwrap();
    let syren = overridden.get("Syren").unwrap();
    let teams: duel::Teams = [
        vec![duel::Unit::from_hero(0, caster), duel::Unit::from_hero(1, syren)],
        vec![duel::Unit::from_hero(0, caster), duel::Unit::from_hero(1, syren)],
    ];
    let (stats, sym) = run_battle(&teams, [0, 0], true);
    assert!(sym);
    assert_eq!(stats.outcome, BattleOutcome::Draw);
    assert_eq!(stats.strikes, 22);
}
