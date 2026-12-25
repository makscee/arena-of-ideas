//! Reproducible matchup and access report. JSON is embedded in the offline lab.
use arena_core::{
    chains::ChainEconomy,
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

fn matchups(tier: u8) -> Value {
    let mut regular = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    let mut controls = BTreeMap::new();
    let mut limits = vec![];
    let mut witnesses = BTreeMap::new();
    let mut spikes = BTreeMap::new();
    let triggers: BTreeSet<_> = POOL.iter().map(|e| e.trigger).collect();
    for i in 0..N {
        let seed = SEED + i;
        let mut pool = field(tier);
        Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
        let enemy: Vec<_> = pool
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, e)| e.unit(i as u16 + 10))
            .collect();
        let partners = |exclude: &[&str]| {
            let mut candidates = pool[3..]
                .iter()
                .copied()
                .filter(|e| !exclude.contains(&e.hero));
            [candidates.next().unwrap(), candidates.next().unwrap()]
        };
        let ally = partners(&["Digger", "Passer", "Wizard", "Planter"]);
        let front = i % 2 == 0;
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
            let peak = stats.peak;
            probe(e.unit(1), partner, stats).unwrap();
            if stats.peak > peak {
                spikes.insert(e.hero,json!({"hero":e.hero,"allies":partner.map(|p|p.hero),"enemy":enemy.iter().map(|u|&u.body.hero).collect::<Vec<_>>(),"seed":seed,"front":front,"fused":false,"equal":false}));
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
            let mut unit = entry("Planter").unit(1);
            let nodes = &mut unit.graph.nodes;
            nodes[0].key = key.into();
            if key == "death" {
                nodes[1].parent = Some((nodes[0].id, Direction::Down));
            }
            unit.validate().unwrap();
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
    json!({"tier":tier,"floor":FLOORS[usize::from(tier-1)],"units":regular,"missiles":pairs,"treant":controls,"witnesses":witnesses,"spikes":spikes,"limits":limits})
}

// Search all two-ability layouts, including reversed ability order and both parents.
fn fusion(a: &Unit, b: &Unit) -> Option<Unit> {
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
                        if draft.place(last, parent.id, q.direction).is_ok() {
                            return draft.confirm().ok();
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
    triples: u32,
    fused: u32,
    non_shield_wins: u32,
    non_shield_draws: u32,
    non_shield_fights: u32,
    early_kept: u32,
}

// Advance shops independently of battle outcomes to keep every floor sample paired.
// Buy copies first, then new heroes. Carry gold. No rerolls or freezes.
fn shops() -> Vec<Floor> {
    let economy = ChainEconomy {
        tier_floors: FLOORS,
        ..Default::default()
    };
    let mut rows: Vec<Floor> = (0..7).map(|_| Floor::default()).collect();
    for seed in SEED..SEED + N {
        let mut sides = [vec![], vec![]];
        let mut gold = [economy.starting_gold; 2];
        let mut fused = false;
        for (i, row) in rows.iter_mut().enumerate() {
            let floor = i as u32 + 1;
            let unlocked = field(economy.unlocked_tier_max(floor));
            for (side, line) in sides.iter_mut().enumerate() {
                if floor > 1 {
                    gold[side] += economy.income_for_floor(floor);
                }
                let mut rng = Rng::derive(seed + side as u64 * N, floor.into(), 0);
                let mut offers: Vec<_> = (0..economy.offer_count_for_floor(floor))
                    .map(|_| unlocked[rng.gen_range(unlocked.len())])
                    .collect();
                loop {
                    let Some((index, buyer, price)) = offers
                        .iter()
                        .enumerate()
                        .filter_map(|(j, e)| {
                            if side == 0 && e.ability == "shield" {
                                return None;
                            }
                            let buyer = line.iter().position(|u: &Unit| u.donor(e.hero).is_some());
                            let prices = if buyer.is_some() {
                                economy.stack_prices
                            } else {
                                economy.prices
                            };
                            let price = prices[e.tier as usize - 1];
                            (price <= gold[side]).then_some((j, buyer, price))
                        })
                        .min_by_key(|(_, _, p)| *p)
                    else {
                        break;
                    };
                    let e = offers.remove(index);
                    gold[side] -= price;
                    if let Some(k) = buyer {
                        line[k].stack(e.hero).unwrap();
                    } else {
                        let u = e.unit((side * 100 + floor as usize * 10 + offers.len()) as u16);
                        if line.len() < 5 {
                            line.insert(0, u);
                        } else {
                            line.push(u);
                        }
                    }
                }
                if side == 0 {
                    row.triples += u32::from(fused || line.iter().any(Unit::triple_ready));
                }
                if !line.iter().any(|u| u.donors.len() > 1) {
                    'search: for a in 0..line.len() {
                        for b in a + 1..line.len() {
                            if let Some(u) = fusion(&line[a], &line[b]) {
                                line[a] = u;
                                line.remove(b);
                                if side == 0 {
                                    fused = true;
                                }
                                break 'search;
                            }
                        }
                    }
                }
            }
            row.fused += u32::from(fused);
            let lines = sides.each_ref().map(|l| &l[..l.len().min(5)]);
            row.early_kept += u32::from(
                lines[0]
                    .iter()
                    .any(|u| u.donors.iter().any(|d| entry(&d.hero).tier == 1)),
            );
            if lines.iter().any(|l| l.is_empty()) {
                continue;
            }
            let result = fight(lines, seed).unwrap();
            row.non_shield_fights += 1;
            row.non_shield_wins += u32::from(result.winner == Some(0));
            row.non_shield_draws += u32::from(result.winner.is_none());
        }
    }
    rows
}

fn main() {
    let sheet: Vec<_> = POOL
        .iter()
        .map(|e| {
            let graph = e.unit(1).graph;
            json!({"entry":e,"house":e.house(),"text":graph::describe(&graph).unwrap(),
            "target":graph::layout(&graph).unwrap()[1].incoming.unwrap().role.label()})
        })
        .collect();
    let tiers: Vec<_> = (1..=4).map(matchups).collect();
    println!(
        "{}",
        json!({"sheet":sheet,"tiers":tiers,"shops":shops(),"n":N,"seed":SEED})
    );
}
