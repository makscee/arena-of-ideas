//! Reproducible matchup and access report. JSON is embedded in the offline lab.
#[path = "roster/contrasts.rs"]
mod contrasts;
#[path = "roster/outliers.rs"]
mod outliers;
#[path = "roster/sustain.rs"]
mod sustain;
#[path = "roster/sweep.rs"]
mod sweep;
#[path = "roster/virus.rs"]
mod virus;
use arena_core::{
    constellation::run::{Action, Edit, Fight, Phase, Pool, Record, Run},
    constellation::{
        graph::{self, Fusion, Unit},
        roster::{lab::*, *},
        *,
    },
    rng::Rng,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const SEED: u64 = 177;
const N: u64 = 128;

fn field(tier: u8) -> Vec<&'static Entry> {
    POOL.iter().filter(|e| e.tier <= tier).collect()
}

#[derive(Default, serde::Serialize)]
struct BodyControl {
    #[serde(flatten)]
    stats: Stats,
    ability_only: u32,
    body_only: u32,
}

impl BodyControl {
    fn record(&mut self, with: bool, without: bool) {
        self.ability_only += u32::from(with && !without);
        self.body_only += u32::from(without && !with);
    }
}

fn matchup_field(tier: u8, seed: u64) -> (Vec<&'static Entry>, Vec<Unit>) {
    let mut pool = field(tier);
    Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
    let enemy = pool[..3]
        .iter()
        .enumerate()
        .map(|(i, e)| e.unit(i as u16 + 10))
        .collect();
    (pool, enemy)
}

fn teammates(pool: &[&'static Entry], exclude: &[&str]) -> [&'static Entry; 2] {
    let mut candidates = pool[3..]
        .iter()
        .copied()
        .filter(|e| !exclude.contains(&e.hero));
    [candidates.next().unwrap(), candidates.next().unwrap()]
}

fn matchups(tier: u8, front: bool) -> Value {
    let mut regular = BTreeMap::new();
    let mut blank = BTreeMap::new();
    let mut partners_test = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    let mut controls = BTreeMap::new();
    let mut limits = vec![];
    let mut witnesses = BTreeMap::new();
    let mut spikes = BTreeMap::new();
    let mut impacts = BTreeMap::new();
    let mut best_loss = BTreeMap::new();
    let mut demos = BTreeMap::new();
    let triggers: BTreeSet<_> = POOL.iter().map(|e| e.trigger).collect();
    for i in 0..N {
        let seed = SEED + i;
        let (pool, enemy) = matchup_field(tier, seed);
        let partners = |exclude: &[&str]| teammates(&pool, exclude);
        let ally = partners(&["Digger", "Passer", "Wizard", "Planter"]);

        let probe = |unit: Unit, partner: [&Entry; 2], stats: &mut Stats| {
            let mut line = [unit, partner[0].unit(2), partner[1].unit(3)];
            if !front {
                line.rotate_left(1);
            }
            let r = fight([&line, &enemy], seed)?;
            stats.record(&r, SourceId(1));
            Ok::<_, combat::Error>(())
        };
        for e in &pool {
            let partner = partners(&[e.hero]);
            let stats = regular.entry(e.hero).or_insert(Stats::default());
            let before = *stats;
            let compare = |team: [&Entry; 2], full: &mut Stats, control: &mut BodyControl| {
                let (wins, body_wins) = (full.wins, control.stats.wins);
                probe(e.unit(1), team, full).unwrap();
                let mut body = e.unit(1);
                body.graph.nodes.truncate(1);
                probe(body, team, &mut control.stats).unwrap();
                control.record(full.wins > wins, control.stats.wins > body_wins);
            };
            compare(partner, stats, blank.entry(e.hero).or_default());
            // Same enemies and seed. Replace one random partner with a known setup.
            let paired = match e.hero {
                "Digger" => Some("Cursed"),
                "Hypnotist" | "Gnat" => Some("Deceptor"),
                "Redirector" => Some("Ritualist"),
                "Balista" => Some("Protector"),
                "Gardener" => Some("Physician"),
                _ => None,
            };
            if let Some(friend) = paired {
                let (ally, full, control) = partners_test
                    .entry(e.hero)
                    .or_insert_with(|| (friend, Stats::default(), BodyControl::default()));
                let mut lineup = [entry(ally), partners(&[e.hero, friend])[0]];
                // Protector needs an ally in front to shield before Shatter can fire.
                if friend == "Protector" {
                    lineup.swap(0, 1);
                }
                compare(lineup, full, control);
            }
            let setup = || {
                json!({
                    "hero":e.hero,"allies":partner.map(|p|p.hero),
                    "enemy":enemy.iter().map(|u|&u.body.hero).collect::<Vec<_>>(),
                    "seed":seed,"front":front,"fused":false,"equal":false
                })
            };
            if stats.peak > before.peak {
                spikes.insert(e.hero, setup());
            }
            let removed = stats.removed - before.removed;
            let best = best_loss.entry(e.hero).or_insert(0);
            if removed > *best {
                *best = removed;
                let outcome = if stats.wins > before.wins {
                    "win"
                } else if stats.draws > before.draws {
                    "draw"
                } else {
                    "loss"
                };
                impacts.insert(e.hero, json!({
                    "setup": setup(), "peak_hp": removed, "peak": stats.raw_damage - before.raw_damage, "peak_result": outcome
                }));
            }
            if stats.useful > before.useful && (e.ability != "feast" || removed > 0) {
                demos.entry(e.hero).or_insert_with(setup);
            }
        }
        for hero in ["Passer", "Wizard"] {
            for fused in [false, true] {
                for equal in [false, true] {
                    let tag = format!(
                        "{hero} {} {}",
                        if fused { "combo" } else { "single" },
                        if equal { "2/4" } else { "printed" }
                    );
                    probe(
                        missile(hero, fused, equal),
                        ally,
                        pairs.entry(tag).or_default(),
                    )
                    .unwrap();
                }
            }
        }
        // Every root has a self port (fallen self for Death). Use the same
        // Treant, body, slot, teammate and opposing formation for every root.
        let mut active = vec![];
        let mut inactive = vec![];
        for &key in &triggers {
            let unit = contrasts::control(key, 1);
            let stats = controls.entry(key).or_insert(Stats::default());
            let before = stats.casts;
            if let Err(err) = probe(unit, ally, stats) {
                limits.push(json!({"seed":seed,"trigger":key,"error":format!("{err:?}")}));
                continue;
            }
            if stats.casts > before {
                active.push(key);
            } else {
                inactive.push(key);
            }
        }
        for a in &active {
            for b in &inactive {
                witnesses.entry(format!("{a}>{b}")).or_insert(seed);
            }
        }
    }
    json!({"partners":partners_test,"demos":demos,"blank":blank,"units":regular,"missiles":pairs,"treant":controls,"witnesses":witnesses,"spikes":spikes,"impacts":impacts,"limits":limits})
}

// Search all two-ability layouts, including reversed ability order and both parents.
fn fusion(a: &Unit, b: &Unit) -> Option<Unit> {
    visit_fusions(a, b, |_| true)
}

// Stop at the first accepted layout or enumerate all for the stress probe.
fn visit_fusions(a: &Unit, b: &Unit, mut accept: impl FnMut(&Unit) -> bool) -> Option<Unit> {
    let mut base = Fusion::new(a, b).ok()?;
    for _ in 0..2 {
        base.clear();
        let root = &base.graph().nodes[0];
        for first in base.inventory() {
            for p in graph::outputs(&root.key).unwrap() {
                let mut draft = base.clone();
                if draft.place(first.id, root.id, p.direction).is_err() {
                    continue;
                }
                let last = draft.inventory()[0].id;
                for parent in [root, &first] {
                    for q in graph::outputs(&parent.key).unwrap() {
                        let mut draft = draft.clone();
                        if draft.place(last, parent.id, q.direction).is_ok() {
                            let unit = draft.confirm().unwrap();
                            if accept(&unit) {
                                return Some(unit);
                            }
                        }
                    }
                }
            }
        }
        base.switch();
    }
    None
}

#[derive(Default, serde::Serialize)]
struct Floor {
    reached: u32,
    triples: u32,
    fused: u32,
    wins: u32,
    draws: u32,
    replacements: u32,
    keep_better: u32,
    promote_better: u32,
    mirror_draws: u32,
    shield_foes: u32,
    shield_wins: u32,
    shield_draws: u32,
}

// No look-ahead. Buy exact copies first, then new bodies. Keep the first
// complete two-parent fusion, trying both roots. All costs come from the run.
fn buy(run: &mut Run, avoid_shield: bool) {
    loop {
        let shop = run.shop();
        let best = shop
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, offer)| {
                if avoid_shield && offer.as_ref()?.unit.graph.nodes[1].key == "shield" {
                    return None;
                }
                let p = shop.purchase(i)?;
                (p.price <= shop.gold).then_some((p.price, i))
            })
            .min();
        let Some((_, i)) = best else {
            break;
        };
        run.apply(Action::Shop(Edit::Buy(i))).unwrap();
    }
}

fn first_fusion(run: &mut Run) -> bool {
    let line = &run.shop().team;
    for left in 0..line.len() {
        for right in left + 1..line.len() {
            if let Some(unit) = fusion(&line[left], &line[right]) {
                run.apply(Action::Shop(Edit::Fuse {
                    left,
                    right,
                    graph: unit.graph,
                }))
                .unwrap();
                return true;
            }
        }
    }
    false
}

// Replay the identical opponent and random stream with one real bench swap.
// A counterfactual never changes the run. A draw, like a loss, costs a life.
fn replacement(row: &mut Floor, run: &Run, pool: &Pool) {
    let Some(slot) = run
        .shop()
        .active()
        .iter()
        .position(|u| entry(&u.body.hero).tier == 1)
    else {
        return;
    };
    let Some(reserve) = run
        .shop()
        .reserve()
        .iter()
        .find(|u| entry(&u.body.hero).tier > 1)
    else {
        return;
    };
    let record = run.last().unwrap();
    let mut teams = record.teams().clone();
    teams[0][slot] = reserve.clone();
    let replay = &record.report().replay;
    let alternate = Record::play(
        pool,
        record.floor(),
        Fight::Climb,
        replay.id,
        replay.seed,
        teams,
    )
    .unwrap();
    let kept = record.report().winner == Some(0);
    let promoted = alternate.report().winner == Some(0);
    row.replacements += 1;
    row.keep_better += u32::from(kept && !promoted);
    row.promote_better += u32::from(promoted && !kept);
}

fn shops(avoid_shield: bool) -> Vec<Floor> {
    let pool = Pool::new(templates(), FLOORS).unwrap();
    let mut rows: Vec<Floor> = (0..7).map(|_| Floor::default()).collect();
    for seed in SEED..SEED + N {
        let mut run = Run::start(pool.clone(), seed, "en").unwrap();
        let mut fused = false;
        for row in &mut rows {
            if run.phase() == Phase::Over {
                break;
            }
            row.reached += 1;
            buy(&mut run, avoid_shield);
            row.triples += u32::from(fused || run.shop().team.iter().any(Unit::triple_ready));
            fused = fused || first_fusion(&mut run);
            row.fused += u32::from(fused);
            run.apply(Action::Fight(Fight::Climb)).unwrap();
            let winner = run.last().unwrap().report().winner;
            row.wins += u32::from(winner == Some(0));
            row.draws += u32::from(winner.is_none());
            let teams = run.last().unwrap().teams();
            if winner.is_none()
                && run.shop().floor == 1
                && teams[0][0].body.hero == teams[1][0].body.hero
            {
                row.mirror_draws += 1;
            }
            if teams[1]
                .iter()
                .any(|u| u.graph.nodes.iter().any(|n| n.key == "shield"))
            {
                row.shield_foes += 1;
                row.shield_wins += u32::from(winner == Some(0));
                row.shield_draws += u32::from(winner.is_none());
            }
            replacement(row, &run, &pool);
            run.apply(Action::Settle).unwrap();
        }
    }
    rows
}

// A duel matrix supplies a fixed pick rule. Never use the tower opponent
// when picking. Separately replay every offer to measure hindsight only.
fn openings() -> Value {
    let heroes = field(1);
    let mut scores = BTreeMap::new();
    let mut duels = Vec::new();
    for hero in &heroes {
        let mut wins = 0;
        let mut draws = 0;
        for foe in &heroes {
            let result = fight([&[hero.unit(1)], &[foe.unit(10)]], SEED).unwrap();
            wins += u32::from(result.winner == Some(0));
            draws += u32::from(result.winner.is_none());
        }
        scores.insert(hero.hero, wins);
        duels.push(json!({"hero":hero.hero,"wins":wins,"draws":draws,"fights":heroes.len()}));
    }
    let pool = Pool::new(templates(), FLOORS).unwrap();
    let batches = [SEED, 5000].map(|start| {
        let (mut changed, mut winnable, mut all_draw, mut draw_to_win) = (0, 0, 0, 0);
        let mut totals = [[0u32; 3]; 2];
        for seed in start..start + N {
            let run = Run::start(pool.clone(), seed, "en").unwrap();
            let offers = &run.shop().offers;
            let pick = (0..offers.len())
                .min_by_key(|&i| {
                    std::cmp::Reverse(scores[offers[i].as_ref().unwrap().unit.body.hero.as_str()])
                })
                .unwrap();
            let mut enemy = None;
            let mut outcomes = Vec::new();
            for i in 0..offers.len() {
                let mut trial = run.clone();
                trial.apply(Action::Shop(Edit::Buy(i))).unwrap();
                trial.apply(Action::Fight(Fight::Climb)).unwrap();
                let record = trial.last().unwrap();
                assert_eq!(
                    enemy.get_or_insert_with(|| record.teams()[1].clone()),
                    &record.teams()[1]
                );
                outcomes.push(record.report().winner.unwrap_or(2));
            }
            for (row, i) in totals.iter_mut().zip([0, pick]) {
                row[outcomes[i]] += 1;
            }
            let win = outcomes.contains(&0);
            changed += u32::from(outcomes.iter().any(|&v| v != outcomes[0]));
            winnable += u32::from(win);
            all_draw += u32::from(outcomes.iter().all(|&v| v == 2));
            draw_to_win += u32::from(outcomes[0] == 2 && win);
        }
        json!({"start":start,"totals":totals,"changed":changed,"winnable":winnable,
               "all_draw":all_draw,"draw_to_win":draw_to_win})
    });
    json!({"duels":duels,"batches":batches})
}

fn pair_audit() -> Value {
    let mut blocked = vec![];
    let mut duplicates = 0;
    for (i, e) in POOL.iter().enumerate() {
        let mut a = e.unit(1);
        for _ in 0..2 {
            a.stack(e.hero).unwrap();
        }
        for partner in &POOL[i + 1..] {
            let b = partner.unit(2);
            if e.ability == partner.ability {
                assert!(matches!(
                    Fusion::new(&a, &b),
                    Err(graph::Error::DuplicateAbility)
                ));
                duplicates += 1;
                continue;
            }
            let mut f = Fusion::new(&a, &b).unwrap();
            for _ in 0..2 {
                f.clear();
                if f.completion() == graph::Completion::Impossible {
                    blocked.push(json!([e.hero, partner.hero, f.body().hero]));
                }
                f.switch();
            }
            fusion(&a, &b)
                .expect("at least one root must fit both abilities")
                .validate()
                .unwrap();
        }
    }
    json!({"blocked":blocked,"duplicates":duplicates,"total":POOL.len()*(POOL.len()-1)/2})
}

// Keep source IDs and opponents fixed when swapping the two reserves.
fn redirector_order() -> [Value; 2] {
    [false, true].map(|middle| {
        let mut line = [
            entry("Ritualist").unit(2),
            entry("Sexton").unit(3),
            entry("Redirector").unit(1),
        ];
        if middle {
            line.swap(1, 2);
        }
        let mut control = line.clone();
        control
            .iter_mut()
            .find(|u| u.graph.owner == SourceId(1))
            .unwrap()
            .graph
            .nodes
            .truncate(1);
        let mut stats = [Stats::default(); 2];
        for seed in SEED..SEED + N {
            let mut pool = field(4);
            Rng::derive(seed, 186, 4).shuffle(&mut pool);
            let enemy = [pool[0].unit(10), pool[1].unit(11), pool[2].unit(12)];
            for (s, team) in stats.iter_mut().zip([&line, &control]) {
                s.record(&fight([team, &enemy], seed).unwrap(), SourceId(1));
            }
        }
        json!({"order":line.map(|u| u.body.hero), "totals":stats})
    })
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("rivals") => return outliers::rivals::run(),
        Some("extended") => return sweep::extended(),
        Some("sweep") => return sweep::run(3),
        Some("sweep5") => return sweep::run(5),
        _ => {}
    }
    let sheet: Vec<_> = POOL
        .iter()
        .map(|e| {
            let graph = e.unit(1).graph;
            json!({"entry":e,"house":e.house(),"text":graph::describe(&graph).unwrap(),
            "target":graph::layout(&graph).unwrap()[1].incoming.unwrap().role.label()})
        })
        .collect();
    let tiers: Vec<_> = (1..=4)
        .map(|tier| {
            json!({
                "floor":FLOORS[tier as usize-1],"tier":tier,
                "front":matchups(tier,true),"back":matchups(tier,false)
            })
        })
        .collect();
    println!(
        "{}",
        json!({
            "sheet": sheet, "tiers": tiers, "openings": openings(), "shops": shops(true), "open": shops(false),
            "rivals": outliers::rivals::snapshot(), "access": outliers::access(),
            "orders": redirector_order(), "outliers": outliers::compare(),
            "sustain": sustain::compare(), "virus": virus::compare(), "mirror": virus::mirror(),
            "contrasts": contrasts::contrasts(), "fusions": pair_audit(), "n": N, "seed": SEED
        })
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hero_has_a_real_payoff_and_no_match_is_dropped() {
        let mut demonstrated = BTreeSet::new();
        for tier in 1..=4 {
            for front in [true, false] {
                let report = matchups(tier, front);
                assert_eq!(report["limits"], json!([]));
                assert_eq!(report["units"]["Victim"]["repeats"], 0);
                for (hero, full) in report["units"].as_object().unwrap() {
                    let check = |real: &Value, body: &Value| {
                        assert_eq!(body["fights"], N);
                        assert_eq!(
                            real["wins"].as_u64().unwrap() + body["body_only"].as_u64().unwrap(),
                            body["wins"].as_u64().unwrap() + body["ability_only"].as_u64().unwrap(),
                            "{hero}"
                        );
                    };
                    check(full, &report["blank"][hero]);
                    if let Some(pair) = report["partners"][hero].as_array() {
                        assert!(entry(pair[0].as_str().unwrap()).tier <= tier);
                        check(&pair[1], &pair[2]);
                    }
                }
                for (hero, setup) in report["spikes"].as_object().unwrap() {
                    let result = play(serde_json::from_value(setup.clone()).unwrap()).unwrap();
                    let stats = &result["stats"];
                    let row = &report["units"][hero];
                    assert_eq!(stats["raw_damage"], row["peak"], "{hero}");
                    assert_eq!(stats["removed"], row["peak_hp"], "{hero}");
                    assert_eq!(stats["peak_result"], row["peak_result"], "{hero}");
                }
                for (hero, impact) in report["impacts"].as_object().unwrap() {
                    let result =
                        play(serde_json::from_value(impact["setup"].clone()).unwrap()).unwrap();
                    let stats = &result["stats"];
                    assert_eq!(stats["raw_damage"], impact["peak"], "{hero}");
                    assert_eq!(stats["removed"], impact["peak_hp"], "{hero}");
                    assert_eq!(stats["peak_result"], impact["peak_result"], "{hero}");
                    assert!(stats["removed"].as_u64() >= report["units"][hero]["peak_hp"].as_u64());
                }
                for (hero, setup) in report["demos"].as_object().unwrap() {
                    let result = play(serde_json::from_value(setup.clone()).unwrap()).unwrap();
                    assert_eq!(result["stats"]["useful"], 1, "{hero}");
                    demonstrated.insert(hero.clone());
                }
            }
        }
        assert_eq!(demonstrated.len(), POOL.len());
    }

    #[test]
    fn three_feast_marks_cannot_drain_a_lethal_strike() {
        let line = [
            entry("Vixen").unit(2),
            entry("Spore").unit(3),
            entry("Bat").unit(1),
        ];
        let enemy = [
            entry("Hypnotist").unit(10),
            entry("Deceptor").unit(11),
            entry("Nurse").unit(12),
        ];
        let report = fight([&line, &enemy], 191).unwrap();
        let (before, clash) = report
            .replay
            .beats
            .windows(2)
            .map(|pair| (&pair[0], &pair[1]))
            .find(|(_, beat)| {
                beat.waves.iter().flatten().any(|e| {
                    e.source == SourceId(1)
                        && e.target == SourceId(10)
                        && report.details[&e.id].kind == combat::Kind::Strike
                })
            })
            .unwrap();
        assert_eq!(
            before
                .statuses
                .iter()
                .filter(|s| s.source == SourceId(1) && s.bearer == SourceId(10) && s.charges == 2)
                .count(),
            3
        );
        assert!(clash.hp.contains(&(SourceId(1), 1)), "{:?}", clash.hp);
        let mut stats = Stats::default();
        stats.record(&report, SourceId(1));
        assert_eq!((stats.removed, stats.useful), (0, 0));
    }

    #[test]
    fn sweep_reaches_both_thorns_placements_after_treant() {
        let mut planter = entry("Planter").unit(1);
        for _ in 0..2 {
            planter.stack("Planter").unwrap();
        }
        let rose = entry("Rose").unit(20);
        let mut hosts = BTreeSet::new();
        visit_fusions(&planter, &rose, |unit| {
            let [root, tree, thorns] = unit.graph.nodes.as_slice() else {
                unreachable!()
            };
            if tree.key == "summon"
                && tree.parent == Some((root.id, Direction::Right))
                && thorns.parent == Some((tree.id, Direction::Right))
            {
                hosts.insert(unit.body.hero.clone());
            }
            false
        });
        assert_eq!(
            hosts,
            BTreeSet::from(["Planter".to_string(), "Rose".to_string()])
        );
    }

    fn recorded_mirror(pool: &Pool, names: &[&str], seed: u64) -> Option<usize> {
        let team: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| entry(name).unit(i as u16 + 1))
            .collect();
        let replay = Record::play(
            pool,
            7,
            Fight::Climb,
            ReplayId(186),
            seed,
            [team.clone(), team],
        )
        .unwrap();
        assert_eq!(Record::load(pool, &replay.save()).unwrap(), replay);
        replay.report().winner
    }

    #[test]
    fn virus_nurse_gnat_mirror_finishes_and_reloads() {
        let pool = Pool::new(templates(), FLOORS).unwrap();
        for names in [["Virus", "Nurse", "Gnat"], ["Virus", "Gnat", "Nurse"]] {
            recorded_mirror(&pool, &names, 9358);
        }
    }

    #[test]
    fn identical_recorded_lineups_can_win_from_either_seat() {
        // After remapping these teams have no distinguishing identity.
        // The seed can pick either side. Each replay must remain stable.
        let pool = Pool::new(templates(), FLOORS).unwrap();
        let team = ["Spore", "Pit", "Physician", "Caster", "Passer"];
        let mut winners = BTreeSet::new();
        for seed in 1676..1676 + N {
            if let Some(side) = recorded_mirror(&pool, &team, seed) {
                winners.insert(side);
            }
        }
        assert_eq!(winners, BTreeSet::from([0, 1]));
    }

    #[test]
    fn printed_matchups_survive_opponent_id_remapping() {
        let pool = Pool::new(templates(), FLOORS).unwrap();
        let mut mismatches = 0;
        for (i, floor) in FLOORS.into_iter().enumerate() {
            for seed in SEED..SEED + N {
                let (entries, enemy) = matchup_field(i as u8 + 1, seed);
                let play = |teams| {
                    Record::play(&pool, floor, Fight::Climb, ReplayId(186), seed, teams)
                        .unwrap()
                        .report()
                        .winner
                };
                for focus in &entries {
                    let [a, b] = teammates(&entries, &[focus.hero]);
                    let mut line = vec![focus.unit(1), a.unit(2), b.unit(3)];
                    for _ in 0..2 {
                        let forward = play([line.clone(), enemy.clone()]);
                        let reverse = play([enemy.clone(), line.clone()]);
                        if forward != reverse.map(|n| 1 - n) {
                            mismatches += 1;
                            eprintln!(
                                "F{floor} seed {seed} {:?} vs {:?} {forward:?} {reverse:?}",
                                line.iter().map(|u| &u.body.hero).collect::<Vec<_>>(),
                                enemy.iter().map(|u| &u.body.hero).collect::<Vec<_>>()
                            );
                        }
                        line.rotate_left(1);
                    }
                }
            }
        }
        assert_eq!(mismatches, 0);
    }

    #[test]
    fn swapping_recorded_teams_preserves_the_winning_lineup() {
        let pool = Pool::new(templates(), FLOORS).unwrap();
        let a = vec![entry("Passer").unit(2), entry("Deceptor").unit(3)];
        let b = vec![entry("Ritualist").unit(10), entry("Caster").unit(11)];
        // Recreate each recording so the opponent receives new owner IDs.
        let play = |teams, seed| {
            let record = Record::play(&pool, 5, Fight::Climb, ReplayId(186), seed, teams).unwrap();
            let loaded = Record::load(&pool, &record.save()).unwrap();
            assert_eq!(loaded, record);
            let report = loaded.report();
            let acted = |hero: &str, kind| {
                let owner = loaded
                    .teams()
                    .iter()
                    .flatten()
                    .find(|u| u.body.hero == hero)
                    .unwrap()
                    .graph
                    .owner;
                report
                    .replay
                    .beats
                    .iter()
                    .flat_map(|b| b.waves.iter().flatten())
                    .any(|e| e.source == owner && report.details[&e.id].kind == kind)
            };
            assert!(acted("Passer", combat::Kind::Hit));
            assert!(acted("Ritualist", combat::Kind::Sacrifice));
            report
                .winner
                .map(|side| loaded.teams()[side][0].body.hero.clone())
        };
        for seed in SEED..SEED + N {
            let forward = play([a.clone(), b.clone()], seed);
            let reversed = play([b.clone(), a.clone()], seed);
            assert_eq!(forward, reversed, "seed {seed}");
        }
    }

    #[test]
    fn fusion_and_late_choices_exist_even_without_shield() {
        let audit = pair_audit();
        assert_eq!(audit["total"], 496);
        let rows = shops(true);
        assert!(rows[1].fused > 0 && rows[2].fused > rows[1].fused);
        assert!(rows[6].keep_better > 0 && rows[6].promote_better > 0);
    }
}
