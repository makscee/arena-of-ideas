//! Count actual alternatives, including the side, host and triple choice.
//! Swapping the order of placing siblings alone is not a new layout.
use super::*;

fn count(focus: Build) -> Value {
    let tier = entry(focus.single).tier.max(entry(focus.triple).tier);
    let pool = field(tier);
    let unit = focus.unit(1);
    let samples = (9000..9012)
        .map(|seed| {
            let mut shuffled = pool.clone();
            Rng::derive(seed, 186, tier.into()).shuffle(&mut shuffled);
            (seed, focus.team(&unit, &shuffled[2..]), shuffled)
        })
        .collect::<Vec<_>>();
    let (mut layouts, mut majority, mut limits) = (0, 0, 0);
    for a in &pool {
        let mut triple = a.unit(10);
        for _ in 0..2 {
            triple.stack(a.hero).unwrap();
        }
        for b in pool.iter().filter(|b| b.ability != a.ability) {
            let mut seen = Vec::new();
            visit_fusions(&triple, &b.unit(40), |candidate| {
                let mut key = candidate.graph.nodes.clone();
                key.sort_by_key(|n| n.id);
                if seen.contains(&key) {
                    return false;
                }
                seen.push(key);
                let mut enemy = candidate.clone();
                enemy.graph.owner = SourceId(10);
                for front in [true, false] {
                    let mut wins = 0;
                    for (seed, line, shuffled) in &samples {
                        let mut foes = vec![enemy.clone()];
                        foes.extend(
                            shuffled
                                .iter()
                                .filter(|e| ![a.hero, b.hero].contains(&e.hero))
                                .take(2)
                                .enumerate()
                                .map(|(i, e)| e.unit(11 + i as u16)),
                        );
                        if !front {
                            foes.rotate_left(1);
                        }
                        match fight([line, &foes], *seed) {
                            Ok(r) => wins += usize::from(r.winner == Some(1)),
                            Err(e) => {
                                limits += 1;
                                eprintln!(
                                    "{e:?} {seed} vs {}+{}: {} x3 + {}, front={front}, {:?}",
                                    focus.triple, focus.single, a.hero, b.hero, enemy.graph.nodes
                                );
                            }
                        }
                    }
                    layouts += 1;
                    majority += usize::from(wins > samples.len() / 2);
                }
                false
            });
        }
    }
    eprintln!(
        "{} + {}: {majority}/{layouts}, {limits} unfinished",
        focus.triple, focus.single
    );
    json!({"pair":[focus.triple,focus.single],"layouts":layouts,"majority":majority,"limits":limits})
}

pub(crate) fn run() {
    let cases = cases();
    let mut rows = vec![];
    for group in cases.chunks(4) {
        std::thread::scope(|s| {
            let tasks = group
                .iter()
                .map(|&(focus, _)| s.spawn(move || count(focus)))
                .collect::<Vec<_>>();
            for task in tasks {
                rows.push(task.join().unwrap());
            }
        });
    }
    assert!(rows.iter().all(|r| r["limits"] == 0));
    println!("{}", serde_json::to_string_pretty(&rows).unwrap());
}
