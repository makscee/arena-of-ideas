//! Balance harness & tower generator for `arena_alchemy`.
//!
//! Usage:
//!   balance [--content FILE] [--threads N] tower   [--out FILE] [--keep N] [--seed S] [--scale F]
//!   balance [--content FILE] [--threads N] report  [--tower FILE] [--baseline FILE] [--seed S] [--scale F]
//!   balance [--content FILE] [--threads N] break   [--tower FILE] [--runs N] [--seed S] [--no-pairs]
//!   balance [--threads N]                  sweep   FILE1 FILE2 ... [--seed S] [--scale F]
//!   balance [--content FILE] [--threads N] explain SEED [--skill S] [--way W] [--tower FILE]

use arena_alchemy::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::Instant;

fn main() {
    if let Err(e) = go() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(2).clamp(1, 6))
        .unwrap_or(1)
}

fn mix(a: u32, b: u32) -> u32 {
    let mut x = a ^ b.wrapping_mul(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

fn go() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut content_path: Option<String> = None;
    let mut threads = default_threads();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--content" => {
                i += 1;
                content_path = Some(args.get(i).ok_or("missing --content path")?.clone());
                i += 1;
            }
            "--threads" => {
                i += 1;
                threads = args
                    .get(i)
                    .ok_or("missing --threads value")?
                    .parse::<usize>()?
                    .max(1);
                i += 1;
            }
            _ => break,
        }
    }
    let cmd = args
        .get(i)
        .map(String::as_str)
        .ok_or("usage: balance [--content FILE] [--threads N] <tower|report|break|starters|sweep|explain> ...")?;
    let rest = &args[i + 1..];

    let load_content = |path: Option<&str>| -> Result<Content, Box<dyn std::error::Error>> {
        match path {
            Some(p) => Ok(Content::load(&fs::read_to_string(p)?)?),
            None => Ok(Content::default()),
        }
    };

    match cmd {
        "starters" => {
            starters(&load_content(content_path.as_deref())?);
            Ok(())
        }
        "tower" => cmd_tower(&load_content(content_path.as_deref())?, rest, threads),
        "report" => cmd_report(&load_content(content_path.as_deref())?, rest, threads),
        "break" => cmd_break(&load_content(content_path.as_deref())?, rest, threads),
        "sweep" => cmd_sweep(rest, threads),
        "explain" => cmd_explain(&load_content(content_path.as_deref())?, rest, threads),
        other => Err(format!("unknown command: {other}").into()),
    }
}

fn starters(c: &Content) {
    let heroes: Vec<_> = c.heroes.iter().filter(|h| h.tier == 1).collect();
    println!("Against each starter, including mirrors, both initiatives. Draws cost a life.");
    for h in &heroes {
        let a = [make(c, 1, h)];
        let mut wins = 0;
        let mut draws = 0;
        let mut active = 0;
        let mut games = 0;
        for other in &heroes {
            let b = [make(c, 2, other)];
            for seed in [0, 1] {
                let f = fight(c, &a, &b, seed, Log::Full);
                wins += usize::from(f.winner == Winner::A);
                draws += usize::from(f.winner == Winner::Draw);
                active += usize::from(f.stats[0].triggers > 0);
                games += 1;
            }
        }
        println!(
            "{:12} {wins}/{games} wins ({:.1}%), {draws} draws, active {active}/{games}",
            h.name,
            100. * wins as f64 / games as f64
        );
    }
}

fn cmd_tower(
    c: &Content,
    args: &[String],
    threads: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut out_path: Option<String> = None;
    let mut seed = 1001u32;
    let mut scale = 1.0f64;
    let mut keep: Option<usize> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--keep" => {
                i += 1;
                keep = Some(args.get(i).ok_or("missing --keep")?.parse()?);
            }
            "--out" => {
                i += 1;
                out_path = Some(args.get(i).ok_or("missing --out path")?.clone());
            }
            "--seed" => {
                i += 1;
                seed = args.get(i).ok_or("missing --seed")?.parse()?;
            }
            "--scale" => {
                i += 1;
                scale = args.get(i).ok_or("missing --scale")?.parse()?;
            }
            a => return Err(format!("unknown arg: {a}").into()),
        }
        i += 1;
    }

    let t0 = Instant::now();
    let (tower, gen_stats) = grow_tower(c, seed, threads, scale);
    let elapsed = t0.elapsed().as_secs_f64();
    println!(
        "Tower grown in {:.2}s ({threads} threads, seed {seed}, scale {scale:.2}):",
        elapsed
    );
    for g in &gen_stats {
        println!(
            "  Gen {}: {:4} runs | clear {:5.1}% | mean floor {:.2} | ghosts/floor {:?}",
            g.generation,
            g.runs,
            g.clear_rate * 100.0,
            g.mean_floor,
            g.ghosts_per_floor
        );
    }
    if let Some(p) = out_path {
        // The shipped tower is an even sample, so it keeps the mix of skills and ways.
        let shipped = match keep {
            Some(n) => tower.sample(n),
            None => tower,
        };
        let json = serde_json::to_string(&shipped)?;
        fs::write(&p, json)?;
        println!("Wrote tower JSON to {p}");
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct WayResult {
    way: Way,
    runs: usize,
    raw_clear: f64,
    se: f64,
    pure_clear: f64,
    mean_buy_purity: f64,
    mean_node_share: f64,
    pass: bool,
}

#[derive(Clone, Debug)]
struct ShowStats {
    fights: usize,
    mean_turns: f64,
    over_6_turns_rate: f64,
    quiet_turn_rate: f64,
    draw_rate: f64,
    duration: [usize; 3],
    draws_by_floor: Vec<usize>,
    f10_count: usize,
    f1_hit_median: u32,
    f1_hit_p90: u32,
    f13_hit_p90: u32,
    f10_hit_median: u32,
    f10_hit_p90: u32,
    f10_hit_max: u32,
    t1_kill_pre5: f64,
    t1_kill_by_floor: [f64; 4],
    budget_spent_f5p: f64,
    fighter_double_turns_solo: Option<u32>,
    fighter_double_turns_from_8: Option<u32>,
}

#[derive(Clone, Debug)]
struct ChoiceStats {
    shops: usize,
    real_choice_rate: f64,
    close_pair_rate: f64,
    spread_rate: f64,
    reroll_best: (f64, usize),
    stack_best: (f64, usize),
    fuse_best: (f64, usize),
    wide_best: (f64, usize),
}

#[derive(Clone, Debug)]
struct BuildingStats {
    units: usize,
    swing10_sane: f64,
    swing10_vs_auto: f64,
    swing10_trigger: f64,
    trigger_tested: usize,
}

#[derive(Clone, Debug)]
struct HeroAudit {
    name: String,
    tier: usize,
    win_raw_pct: f64,
    win_active_pct: f64,
    fodder_only_pct: f64,
    buy_ev_delta: f64,
    buys: usize,
    f1_active_pct: Option<f64>,
}

#[derive(Clone, Debug)]
struct FullReport {
    elapsed_s: f64,
    ways: Vec<WayResult>,
    careless_floor: f64,
    careful_floor: f64,
    skilled_clear: f64,
    skilled_se: f64,
    baseline_skilled_clear: Option<f64>,
    win_count: usize,
    cannon_vitality: usize,
    heroes: Vec<HeroAudit>,
    show: ShowStats,
    choices: ChoiceStats,
    followups: ChoiceStats,
    building: BuildingStats,
    example_wins: Vec<(Way, Vec<Unit>)>,
    gen_stats: Vec<TowerGenStats>,
}

fn binomial_se(p: f64, n: usize) -> f64 {
    if n == 0 {
        return 0.0;
    }
    ((p * (1.0 - p)) / n as f64).sqrt()
}

fn percentile(sorted: &[u32], p: f64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn make_paired_seeds(base: u32, total: usize) -> Vec<u32> {
    let pairs = (total / 2).max(1);
    let mut out = Vec::with_capacity(pairs * 2);
    for i in 0..pairs {
        let b = mix(base, i as u32) & !1;
        out.push(b);
        out.push(b | 1);
    }
    out
}

fn run_full_report(
    c: &Content,
    tower_opt: Option<&Tower>,
    baseline_opt: Option<&Tower>,
    seed: u32,
    threads: usize,
    scale: f64,
) -> FullReport {
    let t_start = Instant::now();
    let sc = |n: usize| ((n as f64 * scale).round() as usize).max(10);

    let (owned_tower, gen_stats) = match tower_opt {
        Some(t) => (t.clone(), vec![]),
        None => grow_tower(c, seed, threads, scale),
    };
    let tower = &owned_tower;

    // 1. Many ways: 7 x 200 Committed Skilled runs on fresh seeds
    let n_way = sc(200);
    let mut way_jobs = Vec::with_capacity(Way::ALL.len() * n_way);
    for (wi, &w) in Way::ALL.iter().enumerate() {
        for i in 0..n_way {
            way_jobs.push((w, mix(seed ^ 0x1111_0000, (wi * 10_000 + i) as u32)));
        }
    }
    let way_traces = parallel_map(&way_jobs, threads, |&(w, s)| {
        play_run(
            c,
            tower,
            s,
            BotConfig::new(Skill::Skilled, Strategy::Committed(w)),
        )
    });

    let mut ways = Vec::new();
    let mut example_wins: Vec<(Way, Vec<Unit>)> = Vec::new();
    for (wi, &w) in Way::ALL.iter().enumerate() {
        let slice = &way_traces[wi * n_way..(wi + 1) * n_way];
        let wins = slice.iter().filter(|t| t.run.won).count();
        let raw_clear = wins as f64 / n_way as f64;
        let se = binomial_se(raw_clear, n_way);

        let mut pure_wins = 0usize;
        let mut buy_purity_sum = 0.0;
        let mut node_share_sum = 0.0;
        let mut node_share_n = 0usize;
        let mut picked_example = false;

        for tr in slice {
            let on_b: u32 = tr.floors.iter().map(|f| f.on_way_buys).sum();
            let tot_b: u32 = tr.floors.iter().map(|f| f.total_buys).sum();
            let bp = if tot_b > 0 {
                on_b as f64 / tot_b as f64
            } else {
                0.0
            };
            buy_purity_sum += bp;

            if let Some(last) = tr.floors.last() {
                let (on_n, tot_n) = way_node_fire_share(&last.fight, w);
                if tot_n > 0 {
                    node_share_sum += on_n as f64 / tot_n as f64;
                    node_share_n += 1;
                }
            }
            let on_abils = tr
                .run
                .team
                .iter()
                .flat_map(|u| u.nodes.iter())
                .filter(|n| w.is_core_ability(n.ability))
                .count();
            let on_trigs = tr
                .run
                .team
                .iter()
                .filter(|u| w.is_core_trigger(u.trigger))
                .count();
            let on_units = tr.run.team.iter().filter(|u| w.unit_is_on_way(u)).count();
            let last_share = tr
                .floors
                .last()
                .map(|last| {
                    let (on_n, tot_n) = way_node_fire_share(&last.fight, w);
                    if tot_n > 0 {
                        on_n as f64 / tot_n as f64
                    } else {
                        0.0
                    }
                })
                .unwrap_or(0.0);
            // Purity guard: genuine archetype must have >=2 on-way units/abilities, >=25% on-way buys,
            // and >=25% of fired nodes coming from its own abilities/triggers (prevents wearing a 1-unit hat).
            let is_pure =
                bp >= 0.25 && (on_abils + on_trigs) >= 2 && on_units >= 2 && last_share >= 0.25;
            if tr.run.won && is_pure {
                pure_wins += 1;
                if !picked_example {
                    example_wins.push((w, tr.run.team.clone()));
                    picked_example = true;
                }
            }
        }
        if !picked_example && let Some(tr) = slice.iter().find(|t| t.run.won) {
            example_wins.push((w, tr.run.team.clone()));
        }
        let pure_clear = pure_wins as f64 / n_way as f64;
        let pass = (0.25..=0.60).contains(&raw_clear) && pure_clear >= 0.20;
        ways.push(WayResult {
            way: w,
            runs: n_way,
            raw_clear,
            se,
            pure_clear,
            mean_buy_purity: buy_purity_sum / n_way as f64,
            mean_node_share: if node_share_n > 0 {
                node_share_sum / node_share_n as f64
            } else {
                0.0
            },
            pass,
        });
    }

    // 2. Fair climb: 400 Careless + 400 Careful + 600 Free-play Skilled
    let n_cl = sc(400);
    let n_cf = sc(400);
    let n_sk = sc(600);
    let cl_seeds: Vec<u32> = (0..n_cl)
        .map(|i| mix(seed ^ 0x2222_0000, i as u32))
        .collect();
    let cf_seeds: Vec<u32> = (0..n_cf)
        .map(|i| mix(seed ^ 0x3333_0000, i as u32))
        .collect();
    let sk_seeds: Vec<u32> = (0..n_sk)
        .map(|i| mix(seed ^ 0x4444_0000, i as u32))
        .collect();

    let cl_traces = parallel_map(&cl_seeds, threads, |&s| {
        play_run(
            c,
            tower,
            s,
            BotConfig::new(Skill::Careless, Strategy::FreePlay),
        )
    });
    let cf_traces = parallel_map(&cf_seeds, threads, |&s| {
        play_run(
            c,
            tower,
            s,
            BotConfig::new(Skill::Careful, Strategy::FreePlay),
        )
    });
    let sk_traces = parallel_map(&sk_seeds, threads, |&s| {
        play_run(
            c,
            tower,
            s,
            BotConfig::new(Skill::Skilled, Strategy::FreePlay),
        )
    });

    let careless_floor = cl_traces.iter().map(|t| t.run.floor as f64).sum::<f64>() / n_cl as f64;
    let careful_floor = cf_traces.iter().map(|t| t.run.floor as f64).sum::<f64>() / n_cf as f64;
    let sk_wins = sk_traces.iter().filter(|t| t.run.won).count();
    let skilled_clear = sk_wins as f64 / n_sk as f64;
    let skilled_se = binomial_se(skilled_clear, n_sk);

    // Optional cross-patch baseline tower check (echo-chamber guard)
    let baseline_skilled_clear = baseline_opt.map(|bt| {
        let n_b = sc(200);
        let b_seeds: Vec<u32> = (0..n_b)
            .map(|i| mix(seed ^ 0x4444_0000, i as u32))
            .collect();
        let trs = parallel_map(&b_seeds, threads, |&s| {
            play_run(c, bt, s, BotConfig::new(Skill::Skilled, Strategy::FreePlay))
        });
        trs.iter().filter(|t| t.run.won).count() as f64 / n_b as f64
    });

    // 3. No dead parts + Floor 1 no-op audit
    let mut win_raw: BTreeMap<String, usize> = BTreeMap::new();
    let mut win_active: BTreeMap<String, usize> = BTreeMap::new();
    let mut win_fodder: BTreeMap<String, usize> = BTreeMap::new();
    let mut bought_wins: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut passed_wins: BTreeMap<String, (usize, usize)> = BTreeMap::new();

    for tr in &sk_traces {
        let won = usize::from(tr.run.won);
        let mut bought_set = BTreeSet::new();
        let mut passed_set = BTreeSet::new();
        let mut stacked_set = BTreeSet::new();
        for fr in &tr.floors {
            for h in &fr.bought_heroes {
                bought_set.insert(h.clone());
            }
            for h in &fr.passed_heroes {
                passed_set.insert(h.clone());
            }
            for h in &fr.stacked_heroes {
                stacked_set.insert(h.clone());
            }
        }
        for h in &bought_set {
            let e = bought_wins.entry(h.clone()).or_default();
            e.0 += won;
            e.1 += 1;
        }
        for h in passed_set.difference(&bought_set) {
            let e = passed_wins.entry(h.clone()).or_default();
            e.0 += won;
            e.1 += 1;
        }
        if tr.run.won {
            let mut present_on_board = BTreeSet::new();
            for u in &tr.run.team {
                for name in &u.looks {
                    present_on_board.insert(name.clone());
                }
            }
            let act_map = tr
                .floors
                .last()
                .map(|fr| side_a_hero_activity(&fr.fight, &fr.team))
                .unwrap_or_default();

            for h in &present_on_board {
                *win_raw.entry(h.clone()).or_default() += 1;
                let fired = act_map.get(h).is_some_and(|&(a, _)| a > 0);
                let kept_trig = c.hero(h).is_some_and(|hd| {
                    tr.run
                        .team
                        .iter()
                        .any(|u| u.looks.contains(h) && u.trigger == hd.trigger)
                });
                if fired || kept_trig {
                    *win_active.entry(h.clone()).or_default() += 1;
                }
            }
            for h in &stacked_set {
                if !present_on_board.contains(h) {
                    *win_fodder.entry(h.clone()).or_default() += 1;
                }
            }
        }
    }

    // Floor 1 no-op audit across all 1400 climb runs
    let mut f1_act: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for tr in cl_traces
        .iter()
        .chain(cf_traces.iter())
        .chain(sk_traces.iter())
    {
        if let Some(f1) = tr.floors.first() {
            for (name, (a, n)) in side_a_hero_activity(&f1.fight, &f1.team) {
                let e = f1_act.entry(name).or_default();
                e.0 += a;
                e.1 += n;
            }
        }
    }

    let mut heroes = Vec::new();
    let denom = sk_wins.max(1) as f64;
    for h in &c.heroes {
        let raw = *win_raw.get(&h.name).unwrap_or(&0) as f64 / denom;
        let act = *win_active.get(&h.name).unwrap_or(&0) as f64 / denom;
        let fod = *win_fodder.get(&h.name).unwrap_or(&0) as f64 / denom;
        let (bw, bn) = *bought_wins.get(&h.name).unwrap_or(&(0, 0));
        let (pw, pn) = *passed_wins.get(&h.name).unwrap_or(&(0, 0));
        let ev_delta = if bn > 0 && pn > 0 {
            (bw as f64 / bn as f64) - (pw as f64 / pn as f64)
        } else {
            0.0
        };
        let f1_active_pct = if h.tier == 1 {
            f1_act
                .get(&h.name)
                .map(|&(a, n)| a as f64 / n.max(1) as f64)
        } else {
            None
        };
        heroes.push(HeroAudit {
            name: h.name.clone(),
            tier: h.tier,
            win_raw_pct: raw,
            win_active_pct: act,
            fodder_only_pct: fod,
            buy_ev_delta: ev_delta,
            buys: bn,
            f1_active_pct,
        });
    }

    // 4. A good show (logged across all climb runs)
    let mut fights = 0usize;
    let mut turn_sum = 0u64;
    let mut over_6_turns = 0usize;
    let mut total_turns_all = 0usize;
    let mut quiet_turns = 0usize;
    let mut draws = 0usize;
    let mut draws_by_floor = vec![0; tower.floors.len()];
    let mut duration = [0; 3];
    let mut f1_hits = Vec::new();
    let mut f13_hits = Vec::new();
    let mut f10_hits = Vec::new();
    let mut pre5_fights = 0usize;
    let mut pre5_t1 = 0usize;
    let mut pre5_fl_n = [0usize; 4];
    let mut pre5_fl_t1 = [0usize; 4];
    let mut f5p_turns = 0usize;
    let mut f5p_spent_turns = 0usize;

    for tr in cl_traces
        .iter()
        .chain(cf_traces.iter())
        .chain(sk_traces.iter())
    {
        for fr in &tr.floors {
            let f = &fr.fight;
            fights += 1;
            turn_sum += u64::from(f.turns);
            if f.turns > 6 {
                over_6_turns += 1;
            }
            for &used in &f.triggers_per_turn {
                total_turns_all += 1;
                if used == 0 {
                    quiet_turns += 1;
                }
            }
            if f.winner == Winner::Draw {
                draws += 1;
                draws_by_floor[fr.floor - 1] += 1;
            }
            duration[match f.turns {
                1 => 0,
                2..=6 => 1,
                _ => 2,
            }] += 1;
            if fr.floor == 1 {
                f1_hits.push(f.biggest_hit);
            }
            if fr.floor <= 3 {
                f13_hits.push(f.biggest_hit);
            }
            if fr.floor == c.floors {
                f10_hits.push(f.biggest_hit);
            }
            if fr.floor < 5 {
                pre5_fights += 1;
                pre5_fl_n[fr.floor - 1] += 1;
                if f.turns == 1 {
                    pre5_t1 += 1;
                    pre5_fl_t1[fr.floor - 1] += 1;
                }
            } else {
                for &used in &f.triggers_per_turn {
                    f5p_turns += 1;
                    if used >= c.budget {
                        f5p_spent_turns += 1;
                    }
                }
            }
        }
    }
    f1_hits.sort_unstable();
    f13_hits.sort_unstable();
    f10_hits.sort_unstable();
    let mut t1_kill_by_floor = [0.0; 4];
    for idx in 0..4 {
        t1_kill_by_floor[idx] = pre5_fl_t1[idx] as f64 / pre5_fl_n[idx].max(1) as f64;
    }
    let (fighter_double_turns_solo, fighter_double_turns_from_8) = measure_fighter_doubling(c);
    let show = ShowStats {
        fights,
        duration,
        draws_by_floor,
        f10_count: f10_hits.len(),
        mean_turns: turn_sum as f64 / fights.max(1) as f64,
        over_6_turns_rate: over_6_turns as f64 / fights.max(1) as f64,
        quiet_turn_rate: quiet_turns as f64 / total_turns_all.max(1) as f64,
        draw_rate: draws as f64 / fights.max(1) as f64,
        f1_hit_median: percentile(&f1_hits, 0.5),
        f1_hit_p90: percentile(&f1_hits, 0.9),
        f13_hit_p90: percentile(&f13_hits, 0.9),
        f10_hit_median: percentile(&f10_hits, 0.5),
        f10_hit_p90: percentile(&f10_hits, 0.9),
        f10_hit_max: f10_hits.last().copied().unwrap_or(0),
        t1_kill_pre5: pre5_t1 as f64 / pre5_fights.max(1) as f64,
        t1_kill_by_floor,
        budget_spent_f5p: f5p_spent_turns as f64 / f5p_turns.max(1) as f64,
        fighter_double_turns_solo,
        fighter_double_turns_from_8,
    };

    // 5. Real choices: sample 400 shops across floors 1..=9 from Skilled runs (CRN + fresh validation)
    let mut shop_pool: Vec<Run> = Vec::new();
    for tr in &sk_traces {
        for fr in &tr.floors {
            if fr.floor <= 9 && fr.shop_start.gold >= c.cost.min(c.stack) {
                shop_pool.push(fr.shop_start.clone());
            }
        }
    }
    // Opening offers alone never test two-gold stacks. Replay the subsequent
    // decisions too, keeping only shops where a paid move is still possible.
    let mut followups = Vec::new();
    for tr in &sk_traces {
        for (fr, actions) in tr
            .floors
            .iter()
            .zip(tr.actions.split_inclusive(|a| *a == Action::StartFight))
        {
            if fr.floor > 9 {
                continue;
            }
            let mut r = fr.shop_start.clone();
            for a in actions.iter().take_while(|a| **a != Action::StartFight) {
                r.act_with_log(c, tower, a.clone(), Log::Result).unwrap();
                if matches!(
                    a,
                    Action::Buy { .. }
                        | Action::BuyAndStack { .. }
                        | Action::Stack { .. }
                        | Action::Seal
                        | Action::Reroll
                ) && r.gold >= c.cost.min(c.stack)
                    && r.offers.iter().flatten().any(|o| {
                        r.gold >= c.cost && r.team.len() < c.team_size
                            || r.gold >= c.stack && r.team.iter().any(|u| stack(u, &o.unit).is_ok())
                    })
                {
                    followups.push(r.clone());
                }
            }
        }
    }
    let sample = |pool: &[Run], salt| {
        let n = sc(400).min(pool.len());
        let sampled: Vec<_> = (0..n).map(|k| (k, &pool[k * pool.len() / n])).collect();
        aggregate_choices(&parallel_map(&sampled, threads, |(k, shop)| {
            analyze_shop_choice(c, tower, shop, mix(seed ^ salt, *k as u32))
        }))
    };
    let choices = sample(&shop_pool, 0x5555_0000);
    let followups = sample(&followups, 0x5555_1111);

    // 6. Building matters: sample 300 distinct fused units from Skilled/Careful runs (sane ports only + trigger swap)
    let mut fused_pool: Vec<(usize, usize, Vec<Unit>)> = Vec::new();
    let mut seen_fused = BTreeSet::new();
    for tr in sk_traces.iter().chain(cf_traces.iter()) {
        for fr in &tr.floors {
            for (u_idx, u) in fr.team.iter().enumerate() {
                if u.nodes.len() >= 2 && seen_fused.insert((fr.floor, u.looks.clone(), u.trigger)) {
                    fused_pool.push((fr.floor, u_idx, fr.team.clone()));
                }
            }
        }
    }
    let n_fused = sc(300).min(fused_pool.len());
    let f_stride = (fused_pool.len() / n_fused.max(1)).max(1);
    let sampled_fused: Vec<(usize, usize, usize, Vec<Unit>)> = (0..n_fused)
        .map(|k| {
            let (fl, ui, tm) = &fused_pool[(k * f_stride) % fused_pool.len()];
            (k, *fl, *ui, tm.clone())
        })
        .collect();

    let build_results = parallel_map(&sampled_fused, threads, |(k, floor, u_idx, team)| {
        analyze_building_unit(
            c,
            tower,
            *floor,
            *u_idx,
            team,
            mix(seed ^ 0x6666_0000, *k as u32),
        )
    });
    let building = aggregate_building(&build_results);

    FullReport {
        elapsed_s: t_start.elapsed().as_secs_f64(),
        ways,
        careless_floor,
        careful_floor,
        skilled_clear,
        skilled_se,
        baseline_skilled_clear,
        win_count: sk_wins,
        cannon_vitality: sk_traces
            .iter()
            .filter(|tr| {
                tr.run.won
                    && tr.run.team.iter().any(|u| {
                        [Ability::Bone, Ability::Vitality]
                            .iter()
                            .all(|a| u.nodes.iter().any(|n| n.ability == *a))
                    })
            })
            .count(),
        heroes,
        show,
        choices,
        followups,
        building,
        example_wins,
        gen_stats,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionClass {
    Wide,
    Fuse,
    Stack,
    Reroll,
}

#[derive(Clone, Debug)]
struct ShopChoiceOutcome {
    close_pair: bool,
    wide_spread: bool,
    elig_wide: bool,
    elig_fuse: bool,
    elig_stack: bool,
    elig_reroll: bool,
    best_class: Option<ActionClass>,
}

fn analyze_shop_choice(c: &Content, tower: &Tower, shop: &Run, seed: u32) -> ShopChoiceOutcome {
    let mut rng = Rng(seed);
    let max_f = tower.floors.len();
    // Independent draws shared by all alternatives in this shop.
    let cur_pool = &tower.floors[(shop.floor - 1).min(max_f - 1)];
    let mut opps: Vec<&[Unit]> = Vec::with_capacity(12);
    for _ in 0..8 {
        opps.push(cur_pool[rng.index(cur_pool.len())].team.as_slice());
    }
    for i in 0..4 {
        let f = if i % 2 == 0 && shop.floor + 1 <= max_f {
            shop.floor + 1
        } else if shop.floor + 2 <= max_f {
            shop.floor + 2
        } else {
            shop.floor
        };
        let pool = &tower.floors[f - 1];
        opps.push(pool[rng.index(pool.len())].team.as_slice());
    }
    let crn_seeds = make_paired_seeds(mix(seed, 1), 96);
    let val_seeds = make_paired_seeds(mix(seed, 2), 96);

    let eval_team = |tm: &[Unit], seeds: &[u32]| -> f64 {
        if tm.is_empty() {
            return 0.0;
        }
        let mut w = 0.0;
        for (i, &s) in seeds.iter().enumerate() {
            let opp = opps[(i / 2) % opps.len()];
            let f = fight(c, tm, opp, s, Log::Result);
            w += match f.winner {
                Winner::A => 1.0,
                Winner::Draw => 0.25,
                Winner::B => 0.0,
            };
        }
        w / seeds.len() as f64
    };

    let mut buy_teams: Vec<Vec<Unit>> = Vec::new();
    let mut class_best: Vec<(ActionClass, Vec<Unit>, f64)> = Vec::new();

    let mut best_for_class = |cls: ActionClass, team: Vec<Unit>, score: f64| {
        if let Some(entry) = class_best.iter_mut().find(|x| x.0 == cls) {
            if score > entry.2 {
                entry.1 = team;
                entry.2 = score;
            }
        } else {
            class_best.push((cls, team, score));
        }
    };

    {
        for (offer, slot) in shop.offers.iter().enumerate() {
            let Some(o) = slot else { continue };
            let mut best_offer_team: Option<(Vec<Unit>, f64)> = None;

            if shop.team.len() < c.team_size {
                for place in [0, shop.team.len()] {
                    let mut r = shop.clone();
                    if r.act_with_log(c, tower, Action::Buy { offer, place }, Log::Result)
                        .is_ok()
                    {
                        let wr = eval_team(&r.team, &crn_seeds);
                        best_for_class(ActionClass::Wide, r.team.clone(), wr);
                        if best_offer_team.as_ref().is_none_or(|b| wr > b.1) {
                            best_offer_team = Some((r.team, wr));
                        }
                    }
                }
            } else if !shop.team.is_empty() {
                // Full board: evaluate replacing the weakest single-ability/lowest-stat unit so every offer is fairly priced.
                let sell_idx = (0..shop.team.len())
                    .min_by_key(|&i| (shop.team[i].nodes.len(), shop.team[i].p + shop.team[i].hp))
                    .unwrap_or(0);
                let mut r = shop.clone();
                if r.act_with_log(c, tower, Action::Sell { unit: sell_idx }, Log::Result)
                    .is_ok()
                    && r.act_with_log(
                        c,
                        tower,
                        Action::Buy {
                            offer,
                            place: r.team.len(),
                        },
                        Log::Result,
                    )
                    .is_ok()
                {
                    let wr = eval_team(&r.team, &crn_seeds);
                    best_for_class(ActionClass::Wide, r.team.clone(), wr);
                    if best_offer_team.as_ref().is_none_or(|b| wr > b.1) {
                        best_offer_team = Some((r.team, wr));
                    }
                }
            }
            for into in 0..shop.team.len() {
                if stack(&shop.team[into], &o.unit).is_ok() {
                    let mut r = shop.clone();
                    if r.act_with_log(c, tower, Action::BuyAndStack { offer, into }, Log::Result)
                        .is_ok()
                    {
                        let wr = eval_team(&r.team, &crn_seeds);
                        best_for_class(ActionClass::Stack, r.team.clone(), wr);
                        if best_offer_team.as_ref().is_none_or(|b| wr > b.1) {
                            best_offer_team = Some((r.team, wr));
                        }
                    }
                }
            }

            if let Some((tm, _)) = best_offer_team {
                buy_teams.push(tm);
            }
        }
    }

    // Board Fuse / Stack (free actions)
    for from in 0..shop.team.len() {
        for into in 0..shop.team.len() {
            if from == into {
                continue;
            }
            if can_fuse(c, &shop.team[into], &shop.team[from]) {
                let mut r = shop.clone();
                if r.act_with_log(c, tower, Action::Fuse { from, into }, Log::Result)
                    .is_ok()
                {
                    for swap in [false, true] {
                        let mut r2 = r.clone();
                        if swap
                            && r2
                                .act_with_log(c, tower, Action::SwapTrigger, Log::Result)
                                .is_err()
                        {
                            continue;
                        }
                        if r2.act_with_log(c, tower, Action::Seal, Log::Result).is_ok() {
                            let wr = eval_team(&r2.team, &crn_seeds);
                            best_for_class(ActionClass::Fuse, r2.team, wr);
                        }
                    }
                }
            }
            if stack(&shop.team[into], &shop.team[from]).is_ok() {
                let mut r = shop.clone();
                if r.act_with_log(c, tower, Action::Stack { from, into }, Log::Result)
                    .is_ok()
                {
                    let wr = eval_team(&r.team, &crn_seeds);
                    best_for_class(ActionClass::Stack, r.team, wr);
                }
            }
        }
    }

    // Reroll class: reroll once and take best affordable action after rerolling
    let elig_reroll = shop.gold
        >= c.reroll
            + if shop.team.is_empty() {
                c.cost
            } else {
                c.stack.min(c.cost)
            };
    if elig_reroll {
        let mut r = shop.clone();
        if r.act_with_log(c, tower, Action::Reroll, Log::Result)
            .is_ok()
        {
            let mut best_after_roll: Option<(Vec<Unit>, f64)> = None;
            for (offer, slot) in r.offers.iter().enumerate() {
                let Some(o) = slot else { continue };
                if r.team.len() < c.team_size {
                    for place in [0, r.team.len()] {
                        let mut r2 = r.clone();
                        if r2
                            .act_with_log(c, tower, Action::Buy { offer, place }, Log::Result)
                            .is_ok()
                        {
                            let wr = eval_team(&r2.team, &crn_seeds);
                            if best_after_roll.as_ref().is_none_or(|b| wr > b.1) {
                                best_after_roll = Some((r2.team, wr));
                            }
                        }
                    }
                }
                for into in 0..r.team.len() {
                    if stack(&r.team[into], &o.unit).is_ok() {
                        let mut r2 = r.clone();
                        if r2
                            .act_with_log(
                                c,
                                tower,
                                Action::BuyAndStack { offer, into },
                                Log::Result,
                            )
                            .is_ok()
                        {
                            let wr = eval_team(&r2.team, &crn_seeds);
                            if best_after_roll.as_ref().is_none_or(|b| wr > b.1) {
                                best_after_roll = Some((r2.team, wr));
                            }
                        }
                    }
                }
            }
            if let Some((tm, wr)) = best_after_roll {
                best_for_class(ActionClass::Reroll, tm, wr);
            }
        }
    }

    // Fresh validation pass on val_seeds to eliminate winner's curse!
    let mut buy_wrs: Vec<f64> = buy_teams
        .iter()
        .map(|tm| eval_team(tm, &val_seeds))
        .collect();
    buy_wrs.sort_by(|a, b| b.total_cmp(a));
    let close_pair = buy_wrs.len() >= 2 && (buy_wrs[0] - buy_wrs[1]) <= 0.05;
    let wide_spread = buy_wrs.len() >= 2 && (buy_wrs[0] - *buy_wrs.last().unwrap()) >= 0.15;

    let elig_wide = class_best.iter().any(|x| x.0 == ActionClass::Wide);
    let elig_fuse = class_best.iter().any(|x| x.0 == ActionClass::Fuse);
    let elig_stack = class_best.iter().any(|x| x.0 == ActionClass::Stack);
    let elig_rr = class_best.iter().any(|x| x.0 == ActionClass::Reroll);

    // Randomize exact ties reproducibly instead of always rewarding the last class.
    for i in 1..class_best.len() {
        class_best.swap(i, rng.index(i + 1));
    }
    let best_class = class_best
        .iter()
        .map(|(cls, tm, _)| (*cls, eval_team(tm, &val_seeds)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(cls, _)| cls);

    ShopChoiceOutcome {
        close_pair,
        wide_spread,
        elig_wide,
        elig_fuse,
        elig_stack,
        elig_reroll: elig_rr,
        best_class,
    }
}

fn aggregate_choices(res: &[ShopChoiceOutcome]) -> ChoiceStats {
    let n = res.len().max(1) as f64;
    let real_n = res.iter().filter(|x| x.close_pair && x.wide_spread).count();
    let close_n = res.iter().filter(|x| x.close_pair).count();
    let spread_n = res.iter().filter(|x| x.wide_spread).count();

    let class_rate = |cls: ActionClass, elig: fn(&ShopChoiceOutcome) -> bool| -> (f64, usize) {
        let e = res.iter().filter(|x| elig(x)).count();
        let w = res
            .iter()
            .filter(|x| elig(x) && x.best_class == Some(cls))
            .count();
        (if e > 0 { w as f64 / e as f64 } else { 0.0 }, e)
    };

    ChoiceStats {
        shops: res.len(),
        real_choice_rate: real_n as f64 / n,
        close_pair_rate: close_n as f64 / n,
        spread_rate: spread_n as f64 / n,
        reroll_best: class_rate(ActionClass::Reroll, |x| x.elig_reroll),
        stack_best: class_rate(ActionClass::Stack, |x| x.elig_stack),
        fuse_best: class_rate(ActionClass::Fuse, |x| x.elig_fuse),
        wide_best: class_rate(ActionClass::Wide, |x| x.elig_wide),
    }
}

#[derive(Clone, Debug)]
struct BuildingOutcome {
    sane_swing10: bool,
    auto_swing10: bool,
    trig_tested: bool,
    trig_swing10: bool,
}

fn analyze_building_unit(
    c: &Content,
    tower: &Tower,
    floor: usize,
    u_idx: usize,
    team: &[Unit],
    seed: u32,
) -> BuildingOutcome {
    let mut rng = Rng(seed);
    let pool = &tower.floors[(floor - 1).min(tower.floors.len() - 1)];
    let opps: Vec<&[Unit]> = (0..16)
        .map(|_| pool[rng.index(pool.len())].team.as_slice())
        .collect();
    let seeds = make_paired_seeds(mix(seed, 7), 80);

    let eval_team = |tm: &[Unit]| -> f64 {
        let mut w = 0.0;
        for (i, &s) in seeds.iter().enumerate() {
            let opp = opps[(i / 2) % opps.len()];
            let f = fight(c, tm, opp, s, Log::Result);
            w += match f.winner {
                Winner::A => 1.0,
                Winner::Draw => 0.25,
                Winner::B => 0.0,
            };
        }
        w / seeds.len() as f64
    };

    let u = &team[u_idx];
    let base_wr = eval_team(team);

    // Collect sane legal node rewires
    let mut sane_wrs = vec![base_wr];
    for act in sane_move_actions(c, u, u_idx).into_iter().take(12) {
        if let Action::MoveAbility { key, to, .. } = act
            && let Ok(nu) = u.move_ability(c, key, to)
        {
            let mut tm = team.to_vec();
            tm[u_idx] = nu;
            sane_wrs.push(eval_team(&tm));
        }
    }

    // Reconstruct the default auto-settled layout for this unit's current trigger
    let mut auto_wr = base_wr;
    if u.looks.len() >= 2 {
        let mut built: Option<Unit> = None;
        for (li, look) in u.looks.iter().enumerate() {
            if let Some(h) = c.hero(look) {
                let mut part = make(c, 500 + li as u32, h);
                if let Some(node) = u.nodes.iter().find(|n| n.ability == h.ability) {
                    part.nodes[0].level = node.level;
                }
                part.battles = 1;
                built = match built {
                    None => Some(part),
                    Some(mut acc) => {
                        acc.battles = 1;
                        let trig = if acc.trigger == u.trigger {
                            acc.trigger
                        } else if part.trigger == u.trigger {
                            part.trigger
                        } else {
                            acc.trigger
                        };
                        fuse(c, &acc, &part, trig).ok().or(Some(acc))
                    }
                };
            }
        }
        if let Some(mut au) = built
            && au.nodes.len() == u.nodes.len()
        {
            au.p = u.p;
            au.hp = u.hp;
            au.id = u.id;
            let mut tm = team.to_vec();
            tm[u_idx] = au;
            auto_wr = eval_team(&tm);
        }
    }

    // Test alternative trigger(s) from the fused portraits
    let mut alt_trigs: BTreeSet<Trigger> = BTreeSet::new();
    for look in &u.looks {
        if let Some(h) = c.hero(look)
            && h.trigger != u.trigger
        {
            alt_trigs.insert(h.trigger);
        }
    }
    let mut trig_swing10 = false;
    let trig_tested = !alt_trigs.is_empty();
    for alt_t in alt_trigs {
        // Build unit with alt trigger via fresh fuse of portraits or swap
        let mut alt_u = u.clone();
        alt_u.trigger = alt_t;
        // Re-settle via clean dummy fusion of portraits so layout is valid for alt_t
        if let Some(rebuilt) = rebuild_with_trigger(c, u, alt_t) {
            let mut tm = team.to_vec();
            tm[u_idx] = rebuilt;
            let awr = eval_team(&tm);
            sane_wrs.push(awr);
            if (awr - base_wr).abs() >= 0.10 {
                trig_swing10 = true;
            }
        }
    }

    let max_wr = sane_wrs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_wr = sane_wrs.iter().copied().fold(f64::INFINITY, f64::min);

    BuildingOutcome {
        sane_swing10: (max_wr - min_wr) >= 0.10,
        auto_swing10: (max_wr - auto_wr) >= 0.10,
        trig_tested,
        trig_swing10,
    }
}

fn rebuild_with_trigger(c: &Content, u: &Unit, trig: Trigger) -> Option<Unit> {
    let mut parts: Vec<Unit> = Vec::new();
    for (i, look) in u.looks.iter().enumerate() {
        let h = c.hero(look)?;
        let mut p = make(c, 700 + i as u32, h);
        if let Some(n) = u.nodes.iter().find(|n| n.ability == h.ability) {
            p.nodes[0].level = n.level;
        }
        p.battles = 1;
        parts.push(p);
    }
    // Put a part that owns `trig` first so `fuse` accepts `trig`.
    let pos = parts.iter().position(|p| p.trigger == trig)?;
    parts.swap(0, pos);
    let mut acc = parts.remove(0);
    for mut p in parts {
        acc.battles = 1;
        p.battles = 1;
        acc = fuse(c, &acc, &p, trig).ok()?;
    }
    acc.p = u.p;
    acc.hp = u.hp;
    acc.id = u.id;
    Some(acc)
}

fn aggregate_building(res: &[BuildingOutcome]) -> BuildingStats {
    let n = res.len().max(1) as f64;
    let sane = res.iter().filter(|x| x.sane_swing10).count();
    let auto = res.iter().filter(|x| x.auto_swing10).count();
    let tt = res.iter().filter(|x| x.trig_tested).count();
    let ts = res
        .iter()
        .filter(|x| x.trig_tested && x.trig_swing10)
        .count();
    BuildingStats {
        units: res.len(),
        swing10_sane: sane as f64 / n,
        swing10_vs_auto: auto as f64 / n,
        swing10_trigger: if tt > 0 { ts as f64 / tt as f64 } else { 0.0 },
        trigger_tested: tt,
    }
}

fn measure_fighter_doubling(c: &Content) -> (Option<u32>, Option<u32>) {
    let Some(fh) = c.hero("Fighter") else {
        return (None, None);
    };
    let dummy = Unit {
        id: 99,
        looks: vec!["Dummy".into()],
        p: 2,
        hp: 500,
        trigger: Trigger::Esummon,
        nodes: vec![Node {
            key: 99,
            ability: Ability::Shield,
            level: 1,
            parent: -1,
            dir: Side::Up,
        }],
        battles: 0,
    };
    let turns_to_double = |mut u: Unit| -> Option<u32> {
        let start_p = u.p;
        u.hp = 500;
        let f = fight(c, &[u], &[dummy.clone()], 0, Log::Full);
        for e in &f.events {
            if let Some(st) = e.after.get("A1")
                && st.p >= start_p * 2
            {
                return Some(e.turn);
            }
        }
        None
    };
    let solo = make(c, 1, fh);
    let mut big = make(c, 1, fh);
    big.p = 8;
    (turns_to_double(solo), turns_to_double(big))
}

fn pass_str(ok: bool) -> &'static str {
    if ok { "PASS" } else { "FAIL" }
}

fn print_report(c: &Content, r: &FullReport) {
    println!("=== ALCHEMY BALANCE REPORT ({:.1}s) ===", r.elapsed_s);
    if !r.gen_stats.is_empty() {
        for g in &r.gen_stats {
            println!(
                "  Tower Gen {}: {:4} runs | clear {:5.1}% | mean floor {:.2} | ghosts {:?}",
                g.generation,
                g.runs,
                g.clear_rate * 100.0,
                g.mean_floor,
                g.ghosts_per_floor
            );
        }
    }

    println!("\n1. MANY WAYS (target: each 25-60%, none >60%, purity-checked)");
    let all_ways_ok = r.ways.iter().all(|w| w.pass);
    for w in &r.ways {
        println!(
            "  {:10} | clear {:5.1}% ±{:4.1}% (n={}) | pure {:5.1}% | buy_purity {:4.0}% | node_share {:4.0}% | {}",
            w.way.name(),
            w.raw_clear * 100.0,
            w.se * 100.0,
            w.runs,
            w.pure_clear * 100.0,
            w.mean_buy_purity * 100.0,
            w.mean_node_share * 100.0,
            pass_str(w.pass)
        );
    }

    println!("\n2. A FAIR CLIMB (Careless F4-6, Careful F7-9, Skilled 30-50%)");
    let cl_ok = (4.0..=6.0).contains(&r.careless_floor);
    let cf_ok = (7.0..=9.0).contains(&r.careful_floor);
    let sk_ok = (0.30..=0.50).contains(&r.skilled_clear);
    println!(
        "  Careless mean floor: {:.2} (target 4.0-6.0) -> {}",
        r.careless_floor,
        pass_str(cl_ok)
    );
    println!(
        "  Careful  mean floor: {:.2} (target 7.0-9.0) -> {}",
        r.careful_floor,
        pass_str(cf_ok)
    );
    println!(
        "  Skilled  clear rate: {:5.1}% ±{:4.1}% (wins={}) (target 30-50%) -> {}",
        r.skilled_clear * 100.0,
        r.skilled_se * 100.0,
        r.win_count,
        pass_str(sk_ok)
    );
    if let Some(b) = r.baseline_skilled_clear {
        println!(
            "  Cross-check vs baseline tower: Skilled clear {:5.1}%",
            b * 100.0
        );
    }

    println!(
        "\n3. REAL CHOICES (n={} shops, CRN M=96 + fresh M=96 validation)",
        r.choices.shops
    );
    let rr_ok = r.choices.reroll_best.0 >= 0.10;
    let st_ok = r.choices.stack_best.0 >= 0.10;
    let fu_ok = r.choices.fuse_best.0 >= 0.10;
    let wi_ok = r.choices.wide_best.0 >= 0.10;
    println!(
        "  (info) Close(<=5pp) & Spread(>=15pp): {:5.1}% (close {:5.1}%, spread {:5.1}%)",
        r.choices.real_choice_rate * 100.0,
        r.choices.close_pair_rate * 100.0,
        r.choices.spread_rate * 100.0,
    );
    println!(
        "  Best action classes (target >=10% each): Reroll {:5.1}% (n={}) {} | Stack {:5.1}% (n={}) {} | Fuse {:5.1}% (n={}) {} | Wide {:5.1}% (n={}) {}",
        r.choices.reroll_best.0 * 100.0,
        r.choices.reroll_best.1,
        pass_str(rr_ok),
        r.choices.stack_best.0 * 100.0,
        r.choices.stack_best.1,
        pass_str(st_ok),
        r.choices.fuse_best.0 * 100.0,
        r.choices.fuse_best.1,
        pass_str(fu_ok),
        r.choices.wide_best.0 * 100.0,
        r.choices.wide_best.1,
        pass_str(wi_ok),
    );

    let f = &r.followups;
    println!(
        "  Follow-up choices (n={}): Reroll {:.1}% (n={}) | Stack {:.1}% (n={}) | Fuse {:.1}% (n={}) | Wide {:.1}% (n={})",
        f.shops,
        f.reroll_best.0 * 100.,
        f.reroll_best.1,
        f.stack_best.0 * 100.,
        f.stack_best.1,
        f.fuse_best.0 * 100.,
        f.fuse_best.1,
        f.wide_best.0 * 100.,
        f.wide_best.1
    );
    println!(
        "\n4. BUILDING MATTERS (n={} fused units, sane ports + trigger swap, CRN M=80)",
        r.building.units
    );
    let b_ok = r.building.swing10_sane >= 0.50;
    println!(
        "  >=10pp swing (sane variants): {:5.1}% (target >=50%) -> {} | vs default auto: {:5.1}% | trigger swap: {:5.1}% (n={})",
        r.building.swing10_sane * 100.0,
        pass_str(b_ok),
        r.building.swing10_vs_auto * 100.0,
        r.building.swing10_trigger * 100.0,
        r.building.trigger_tested
    );

    println!(
        "\n5. NO DEAD PARTS (wins={}, all >0%, none >35%, no F1 no-op)",
        r.win_count
    );
    println!(
        "  Bone Cannon and Vitality on one unit: {}/{} wins",
        r.cannon_vitality, r.win_count
    );
    let dead: Vec<&HeroAudit> = r.heroes.iter().filter(|h| h.win_raw_pct == 0.0).collect();
    let over: Vec<&HeroAudit> = r.heroes.iter().filter(|h| h.win_raw_pct > 0.35).collect();
    let f1_noop: Vec<&HeroAudit> = r
        .heroes
        .iter()
        .filter(|h| h.f1_active_pct.is_some_and(|p| p < 0.25))
        .collect();
    let parts_ok = dead.is_empty() && over.is_empty() && f1_noop.is_empty();
    println!(
        "  Summary: {} dead (0%), {} overused (>35%), {} F1 low-activity (<25%) -> {}",
        dead.len(),
        over.len(),
        f1_noop.len(),
        pass_str(parts_ok)
    );
    let mut sorted_h = r.heroes.clone();
    sorted_h.sort_by(|a, b| b.win_raw_pct.total_cmp(&a.win_raw_pct));
    println!("  Top 8 heroes in wins:");
    for h in sorted_h.iter().take(8) {
        println!(
            "    T{} {:12} raw {:5.1}% | active {:5.1}% | fodder {:4.1}% | buyEV {:+5.1}pp (n={})",
            h.tier,
            h.name,
            h.win_raw_pct * 100.0,
            h.win_active_pct * 100.0,
            h.fodder_only_pct * 100.0,
            h.buy_ev_delta * 100.0,
            h.buys
        );
    }
    println!("  Bottom 8 heroes in wins:");
    for h in sorted_h.iter().rev().take(8) {
        println!(
            "    T{} {:12} raw {:5.1}% | active {:5.1}% | fodder {:4.1}% | buyEV {:+5.1}pp (n={})",
            h.tier,
            h.name,
            h.win_raw_pct * 100.0,
            h.win_active_pct * 100.0,
            h.fodder_only_pct * 100.0,
            h.buy_ev_delta * 100.0,
            h.buys
        );
    }
    println!("  Floor 1 hero nonzero-effect rate:");
    for h in r.heroes.iter().filter(|h| h.tier == 1) {
        println!(
            "    {:12} active {:5.1}%",
            h.name,
            h.f1_active_pct.unwrap_or(0.0) * 100.0
        );
    }

    println!("\n6. A GOOD SHOW (n={} fights)", r.show.fights);
    println!(
        "  Turn counts (1, 2–6, 7+): {:?} | Draws by floor: {:?} | F10 fights: {}",
        r.show.duration, r.show.draws_by_floor, r.show.f10_count
    );
    let t_ok = (2.0..=6.0).contains(&r.show.mean_turns);
    let d_ok = r.show.draw_rate < 0.03;
    let t1_ok = r.show.t1_kill_pre5 < 0.05;
    let sp_ok = (0.10..=0.40).contains(&r.show.budget_spent_f5p);
    let h1_ok = (2..=12).contains(&r.show.f1_hit_median);
    let h13_ok = r.show.f13_hit_p90 < 25;
    let h10_ok = r.show.f10_hit_p90 >= 100;
    println!(
        "  Mean turns: {:.2} (target 2-6) {} | >6 turns: {:4.1}% | Quiet turns (0 trigs): {:4.1}% | Draws: {:4.2}% (<3%) {}",
        r.show.mean_turns,
        pass_str(t_ok),
        r.show.over_6_turns_rate * 100.0,
        r.show.quiet_turn_rate * 100.0,
        r.show.draw_rate * 100.0,
        pass_str(d_ok)
    );
    println!(
        "  Biggest hit: F1 med {} p90 {} (~5) {} | F1-3 p90 {} (<25) {} | F10 med {} p90 {} max {} (100s-1000s) {}",
        r.show.f1_hit_median,
        r.show.f1_hit_p90,
        pass_str(h1_ok),
        r.show.f13_hit_p90,
        pass_str(h13_ok),
        r.show.f10_hit_median,
        r.show.f10_hit_p90,
        r.show.f10_hit_max,
        pass_str(h10_ok)
    );
    println!(
        "  Turns to double Fighter power: base {:?} | from 8 {:?} (target >=4) | Pre-F5 T1 kills: {:4.2}% [F1:{:.1}% F2:{:.1}% F3:{:.1}% F4:{:.1}%] (<5%) {} | F5+ budget spent: {:5.1}% (10-40%) {}",
        r.show.fighter_double_turns_solo,
        r.show.fighter_double_turns_from_8,
        r.show.t1_kill_pre5 * 100.0,
        r.show.t1_kill_by_floor[0] * 100.0,
        r.show.t1_kill_by_floor[1] * 100.0,
        r.show.t1_kill_by_floor[2] * 100.0,
        r.show.t1_kill_by_floor[3] * 100.0,
        pass_str(t1_ok),
        r.show.budget_spent_f5p * 100.0,
        pass_str(sp_ok)
    );

    println!("\nEXAMPLE WINNING TEAMS:");
    for (w, tm) in r.example_wins.iter().take(5) {
        println!("  [{}]", w.name());
        println!("{}", format_team_chains(c, tm));
    }

    let overall = all_ways_ok
        && cl_ok
        && cf_ok
        && sk_ok
        && rr_ok
        && st_ok
        && fu_ok
        && wi_ok
        && b_ok
        && parts_ok
        && t_ok
        && d_ok
        && t1_ok
        && sp_ok
        && h1_ok
        && h10_ok;
    println!("\nOVERALL: {}", pass_str(overall));
}

fn cmd_report(
    c: &Content,
    args: &[String],
    threads: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut tower_path: Option<String> = None;
    let mut baseline_path: Option<String> = None;
    let mut seed = 2026u32;
    let mut scale = 1.0f64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tower" => {
                i += 1;
                tower_path = Some(args.get(i).ok_or("missing --tower path")?.clone());
            }
            "--baseline" => {
                i += 1;
                baseline_path = Some(args.get(i).ok_or("missing --baseline path")?.clone());
            }
            "--seed" => {
                i += 1;
                seed = args.get(i).ok_or("missing --seed")?.parse()?;
            }
            "--scale" => {
                i += 1;
                scale = args.get(i).ok_or("missing --scale")?.parse()?;
            }
            a => return Err(format!("unknown arg: {a}").into()),
        }
        i += 1;
    }
    let tower = match tower_path {
        Some(p) => Some(Tower::load(c, &fs::read_to_string(p)?)?),
        None => None,
    };
    let baseline = match baseline_path {
        Some(p) => Some(Tower::load(c, &fs::read_to_string(p)?)?),
        None => None,
    };
    let report = run_full_report(c, tower.as_ref(), baseline.as_ref(), seed, threads, scale);
    print_report(c, &report);
    Ok(())
}

fn cmd_sweep(args: &[String], threads: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    let mut seed = 2026u32;
    let mut scale = 0.5f64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                i += 1;
                seed = args.get(i).ok_or("missing --seed")?.parse()?;
            }
            "--scale" => {
                i += 1;
                scale = args.get(i).ok_or("missing --scale")?.parse()?;
            }
            p => files.push(p.to_string()),
        }
        i += 1;
    }
    if files.is_empty() {
        return Err("usage: balance sweep FILE1 [FILE2 ...] [--seed S] [--scale F]".into());
    }

    println!(
        "{:<24} | {:>5} {:>5} {:>6} | {:>11} | {:>5} | {:>4} {:>4} {:>5} {:>5} {:>4} {:>5} {:>4} {:>4}",
        "File",
        "CL_Fl",
        "CF_Fl",
        "SK_Clr",
        "Ways(min-mx)",
        "Build",
        "Dead",
        ">35%",
        "Draws",
        "T1<5",
        "F13p",
        ">6t%",
        "Qut%",
        "Fdbl"
    );
    println!("{}", "-".repeat(126));
    for f in &files {
        let c = Content::load(&fs::read_to_string(f)?)?;
        let r = run_full_report(&c, None, None, seed, threads, scale);
        let min_w = r
            .ways
            .iter()
            .map(|w| w.raw_clear)
            .fold(f64::INFINITY, f64::min);
        let max_w = r
            .ways
            .iter()
            .map(|w| w.raw_clear)
            .fold(f64::NEG_INFINITY, f64::max);
        let dead = r.heroes.iter().filter(|h| h.win_raw_pct == 0.0).count();
        let over = r.heroes.iter().filter(|h| h.win_raw_pct > 0.35).count();
        let label = std::path::Path::new(f)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(f);
        let dbl = match (
            r.show.fighter_double_turns_solo,
            r.show.fighter_double_turns_from_8,
        ) {
            (Some(a), Some(b)) => format!("{a}/{b}"),
            (Some(a), None) => format!("{a}/-"),
            (None, Some(b)) => format!("-/{b}"),
            (None, None) => "-/-".into(),
        };
        println!(
            "{:<24} | {:>5.2} {:>5.2} {:>5.1}% | {:>4.0}%-{:<4.0}%  | {:>4.0}% | {:>4} {:>4} {:>4.1}% {:>4.1}% {:>4} {:>4.0}% {:>3.0}% {:>4}",
            label,
            r.careless_floor,
            r.careful_floor,
            r.skilled_clear * 100.0,
            min_w * 100.0,
            max_w * 100.0,
            r.building.swing10_sane * 100.0,
            dead,
            over,
            r.show.draw_rate * 100.0,
            r.show.t1_kill_pre5 * 100.0,
            r.show.f13_hit_p90,
            r.show.over_6_turns_rate * 100.0,
            r.show.quiet_turn_rate * 100.0,
            dbl,
        );
    }
    Ok(())
}

fn cmd_explain(
    c: &Content,
    args: &[String],
    threads: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let seed: u32 = args
        .first()
        .ok_or("usage: balance explain SEED [--skill careless|careful|skilled] [--way NAME] [--tower FILE]")?
        .parse()?;
    let mut skill = Skill::Skilled;
    let mut strategy = Strategy::FreePlay;
    let mut tower_path: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--skill" => {
                i += 1;
                skill = Skill::parse(args.get(i).ok_or("missing --skill")?)?;
            }
            "--way" => {
                i += 1;
                strategy = Strategy::Committed(Way::parse(args.get(i).ok_or("missing --way")?)?);
            }
            "--tower" => {
                i += 1;
                tower_path = Some(args.get(i).ok_or("missing --tower")?.clone());
            }
            a => return Err(format!("unknown arg: {a}").into()),
        }
        i += 1;
    }

    let tower = match tower_path {
        Some(p) => Tower::load(c, &fs::read_to_string(p)?)?,
        None => grow_tower(c, 1001, threads, 0.25).0,
    };

    let cfg = BotConfig {
        skill,
        strategy,
        explain: true,
    };
    let tr = play_run(c, &tower, seed, cfg);

    println!(
        "=== EXPLAIN RUN seed={seed} skill={} strategy={} chosen_way={:?} ===",
        skill.name(),
        strategy.label(),
        tr.chosen_way
    );
    for fr in &tr.floors {
        println!(
            "\n--- Floor {} (gold {}, lives {}, W{}-L{}) ---",
            fr.floor,
            fr.shop_start.gold,
            fr.shop_start.lives,
            fr.shop_start.wins,
            fr.shop_start.losses
        );
        print!("Offers: ");
        for (oi, s) in fr.shop_start.offers.iter().enumerate() {
            if let Some(o) = s {
                print!(
                    "[{oi}] {}{} ({}/{} {:?}->{:?} lv{})  ",
                    o.unit.looks[0],
                    if o.frozen { "*" } else { "" },
                    o.unit.p,
                    o.unit.hp,
                    o.unit.trigger,
                    o.unit.nodes[0].ability,
                    o.unit.nodes[0].level
                );
            }
        }
        println!();
        println!("Enemy ({}):", fr.opponent.origin.strategy);
        println!("{}", format_team_chains(c, &fr.opponent.team));
        println!("Decisions:");
        for d in tr.decisions.iter().filter(|d| d.floor == fr.floor) {
            println!("  {:?}  -- {}", d.action, d.reason);
        }
        println!("Team sent to fight:");
        println!("{}", format_team_chains(c, &fr.team));
        println!(
            "Fight result: {:?} in {} turns | biggest hit {} | triggers/turn {:?} | budget spent: {}",
            fr.fight.winner,
            fr.fight.turns,
            fr.fight.biggest_hit,
            fr.fight.triggers_per_turn,
            fr.fight.spent
        );
    }
    println!(
        "\nFINAL: {} on Floor {} (W{}-L{}, {} total actions, replay verified)",
        if tr.run.won { "CHAMPION!" } else { "DEFEATED" },
        tr.run.floor,
        tr.run.wins,
        tr.run.losses,
        tr.actions.len()
    );
    let replayed = Run::replay(c, &tower, seed, &tr.actions)?;
    assert_eq!(replayed, tr.run);
    Ok(())
}

fn cmd_break(
    c: &Content,
    args: &[String],
    threads: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut tower_path: Option<String> = None;
    let mut runs = 300usize;
    let mut seed = 4242u32;
    let mut scan_pairs = true;
    let mut pairs_only = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tower" => {
                i += 1;
                tower_path = Some(args.get(i).ok_or("missing --tower")?.clone());
            }
            "--runs" => {
                i += 1;
                runs = args.get(i).ok_or("missing --runs")?.parse()?;
            }
            "--seed" => {
                i += 1;
                seed = args.get(i).ok_or("missing --seed")?.parse()?;
            }
            "--no-pairs" => {
                scan_pairs = false;
            }
            "--pairs-only" => {
                pairs_only = true;
            }
            a => return Err(format!("unknown arg: {a}").into()),
        }
        i += 1;
    }

    let tower = match tower_path {
        Some(p) => Tower::load(c, &fs::read_to_string(p)?)?,
        None => {
            // Load shipped tower.json if valid for this content, else grow a fresh 60/floor tower.
            Tower::load(c, include_str!("../../tower.json"))
                .unwrap_or_else(|_| grow_tower(c, 1337, threads, 1.0).0.sample(60))
        }
    };

    let t0 = Instant::now();
    let seeds: Vec<u32> = (0..runs).map(|k| mix(seed, k as u32)).collect();

    let mut all_traces: Vec<RunTrace> = Vec::new();
    if !pairs_only {
        // Baseline Skilled FreePlay
        let sk_traces = parallel_map(&seeds, threads, |&s| {
            play_run(
                c,
                &tower,
                s,
                BotConfig::new(Skill::Skilled, Strategy::FreePlay),
            )
        });
        let sk_clear = sk_traces.iter().filter(|t| t.run.won).count() as f64 / runs as f64;
        let sk_floor = sk_traces.iter().map(|t| t.run.floor as f64).sum::<f64>() / runs as f64;
        let sk_se = binomial_se(sk_clear, runs);

        let kinds = [
            Degenerate::OneGiant,
            Degenerate::GiantStackSpam,
            Degenerate::StatsOnly,
            Degenerate::NeverFuse,
            Degenerate::NeverStack,
            Degenerate::StartSpam,
        ];

        println!(
            "=== DEGENERATE & EXPLOIT AUDIT (n={runs}/player, {threads} threads, seed {seed}) ==="
        );
        println!(
            "{:<22} | {:>7} {:>6} | {:>6} | {:>7} | {}",
            "Player", "Clear%", "±SE", "Floor", "vs SK", "Check"
        );
        println!("{}", "-".repeat(76));
        println!(
            "{:<22} | {:>6.1}% {:>5.1}% | {:>6.2} | {:>7} | baseline",
            "skilled-free-play",
            sk_clear * 100.0,
            sk_se * 100.0,
            sk_floor,
            "0.0pp"
        );

        all_traces.extend(sk_traces);
        for kind in kinds {
            let trs = parallel_map(&seeds, threads, |&s| {
                play_degenerate_run(c, &tower, s, kind, false)
            });
            let clear = trs.iter().filter(|t| t.run.won).count() as f64 / runs as f64;
            let se = binomial_se(clear, runs);
            let floor = trs.iter().map(|t| t.run.floor as f64).sum::<f64>() / runs as f64;
            let diff_pp = (clear - sk_clear) * 100.0;
            let verdict = match kind {
                Degenerate::OneGiant | Degenerate::StatsOnly => {
                    let ok = clear < 0.20 && (sk_clear - clear) >= 0.10;
                    format!("<20% & >=10pp below SK: {}", pass_str(ok))
                }
                _ => {
                    let ok = (sk_clear - clear) >= 0.10;
                    format!(">=10pp below SK: {}", pass_str(ok))
                }
            };
            println!(
                "{:<22} | {:>6.1}% {:>5.1}% | {:>6.2} | {:>+6.1}pp | {}",
                kind.label(c),
                clear * 100.0,
                se * 100.0,
                floor,
                diff_pp,
                verdict
            );
            all_traces.extend(trs);
        }
    }

    // 4. One combo by heart: screen all 666 pairs fast (n=20), then confirm top 12 at n=runs (300)!
    if scan_pairs {
        let t_p = Instant::now();
        let mut pairs = Vec::new();
        for a in 0..c.heroes.len() {
            for b in (a + 1)..c.heroes.len() {
                pairs.push((a, b));
            }
        }
        let screen_n = 20usize;
        let screen_seeds: Vec<u32> = (0..screen_n)
            .map(|k| mix(seed ^ 0x7777, k as u32))
            .collect();
        let screened: Vec<((usize, usize), usize)> = parallel_map(&pairs, threads, |&(a, b)| {
            let mut wins = 0;
            for &s in &screen_seeds {
                if play_degenerate_run(c, &tower, s, Degenerate::OnePair(a, b), true)
                    .run
                    .won
                {
                    wins += 1;
                }
            }
            ((a, b), wins)
        });
        let mut ranked = screened;
        ranked.sort_by(|x, y| y.1.cmp(&x.1));

        println!(
            "\nTOP 10 HERO PAIRS ('one combo by heart', screened {} pairs in {:.1}s, confirmed n={runs}):",
            pairs.len(),
            t_p.elapsed().as_secs_f64()
        );
        let mut confirmed = Vec::new();
        for &((a, b), _) in ranked.iter().take(12) {
            let trs = parallel_map(&seeds, threads, |&s| {
                play_degenerate_run(c, &tower, s, Degenerate::OnePair(a, b), false)
            });
            let clear = trs.iter().filter(|t| t.run.won).count() as f64 / runs as f64;
            let floor = trs.iter().map(|t| t.run.floor as f64).sum::<f64>() / runs as f64;
            let se = binomial_se(clear, runs);
            confirmed.push((a, b, clear, se, floor));
        }
        confirmed.sort_by(|x, y| y.2.total_cmp(&x.2));
        for (rank, &(a, b, clear, se, floor)) in confirmed.iter().take(10).enumerate() {
            println!(
                "  {:2}. {:12} + {:12} | clear {:5.1}% ±{:4.1}% | floor {:.2} | <=60% {}",
                rank + 1,
                c.heroes[a].name,
                c.heroes[b].name,
                clear * 100.0,
                se * 100.0,
                floor,
                pass_str(clear <= 0.60)
            );
        }
    }

    if !pairs_only {
        // 6. Billion-hit (>=100k, >=1M, >=100M) and Floor-4 Turn-1 kill forensic audit
        let mut tot_fights = 0usize;
        let mut hits_100k = 0usize;
        let mut hits_1m = 0usize;
        let mut hits_100m = 0usize;
        let mut by_floor_100m = [0usize; 11];
        let mut giant_hit_examples: Vec<(u32, usize, u32, Vec<Unit>)> = Vec::new();
        let mut f4_fights = 0usize;
        let mut f4_t1 = 0usize;
        let mut f4_t1_heroes: BTreeMap<String, usize> = BTreeMap::new();
        let mut f4_t1_trigs: BTreeMap<Trigger, usize> = BTreeMap::new();

        for tr in &all_traces {
            for fr in &tr.floors {
                tot_fights += 1;
                let bh = fr.fight.biggest_hit;
                if bh >= 100_000 {
                    hits_100k += 1;
                }
                if bh >= 1_000_000 {
                    hits_1m += 1;
                }
                if bh >= 100_000_000 {
                    hits_100m += 1;
                    if fr.floor < by_floor_100m.len() {
                        by_floor_100m[fr.floor] += 1;
                    }
                    if giant_hit_examples.len() < 8 {
                        let team = if fr.fight.winner == Winner::B {
                            fr.opponent.team.clone()
                        } else {
                            fr.team.clone()
                        };
                        giant_hit_examples.push((bh, fr.floor, fr.fight.turns, team));
                    }
                }
                if fr.floor == 4 {
                    f4_fights += 1;
                    if fr.fight.turns == 1 {
                        f4_t1 += 1;
                        let winner_team = if fr.fight.winner == Winner::B {
                            &fr.opponent.team
                        } else {
                            &fr.team
                        };
                        for u in winner_team {
                            *f4_t1_trigs.entry(u.trigger).or_default() += 1;
                            for l in &u.looks {
                                *f4_t1_heroes.entry(l.clone()).or_default() += 1;
                            }
                        }
                    }
                }
            }
        }

        println!("\nEXTREME-HIT AUDIT (across {tot_fights} fights):");
        println!(
            "  >=100k: {} ({:.2}%) | >=1M: {} ({:.2}%) | >=100M (~1e9): {} ({:.3}%)",
            hits_100k,
            hits_100k as f64 / tot_fights.max(1) as f64 * 100.0,
            hits_1m,
            hits_1m as f64 / tot_fights.max(1) as f64 * 100.0,
            hits_100m,
            hits_100m as f64 / tot_fights.max(1) as f64 * 100.0,
        );
        print!("  >=100M by floor:");
        for fl in 1..=10 {
            if by_floor_100m[fl] > 0 {
                print!(" F{}:{}", fl, by_floor_100m[fl]);
            }
        }
        println!();
        giant_hit_examples.sort_by(|a, b| b.0.cmp(&a.0));
        for (idx, (bh, fl, turns, tm)) in giant_hit_examples.iter().take(4).enumerate() {
            println!(
                "  Example {} (hit {} on Floor {}, {}t):",
                idx + 1,
                bh,
                fl,
                turns
            );
            println!("{}", format_team_chains(c, tm));
        }

        let mut top_f4h: Vec<_> = f4_t1_heroes.into_iter().collect();
        top_f4h.sort_by(|a, b| b.1.cmp(&a.1));
        let mut top_f4t: Vec<_> = f4_t1_trigs.into_iter().collect();
        top_f4t.sort_by(|a, b| b.1.cmp(&a.1));
        println!(
            "\nFLOOR-4 TURN-1 KILL AUDIT: {f4_t1}/{f4_fights} ({:.2}%)",
            f4_t1 as f64 / f4_fights.max(1) as f64 * 100.0
        );
        print!("  Top heroes in F4 T1 kills: ");
        for (h, n) in top_f4h.iter().take(8) {
            print!("{h}({n}) ");
        }
        println!();
        print!("  Top triggers in F4 T1 kills: ");
        for (t, n) in top_f4t.iter().take(6) {
            print!("{t:?}({n}) ");
        }
        println!("\nDone in {:.1}s", t0.elapsed().as_secs_f64());
    } else {
        println!("\nDone in {:.1}s", t0.elapsed().as_secs_f64());
    }
    Ok(())
}
