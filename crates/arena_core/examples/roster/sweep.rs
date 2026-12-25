//! Exercise every legal 10g placement at unlock. Carry Treant and Plague
//! into the late pools too, where new observers can create reaction loops.
use super::*;

pub(super) fn run(size: usize) {
    let trials = if size == 5 { 72 } else { 32 };
    let mut layouts = 0;
    let mut fights = 0;
    let mut failed = 0;
    for triple in POOL {
        let mut a = triple.unit(1);
        for _ in 0..2 {
            a.stack(triple.hero).unwrap();
        }
        for other in POOL.iter().filter(|e| e.ability != triple.ability) {
            let b = other.unit(20);
            let tokens = [triple, other]
                .iter()
                .any(|e| matches!(e.ability, "summon" | "plague"));
            let unlock = triple.tier.max(other.tier);
            let mut candidates = Vec::new();
            visit_fusions(&a, &b, |unit| {
                let mut unit = unit.clone();
                unit.graph.owner = SourceId(1);
                if !candidates.contains(&unit) {
                    candidates.push(unit);
                }
                false
            });
            assert!(!candidates.is_empty());
            layouts += candidates.len();
            for tier in unlock..=4 {
                if tier != unlock && !(tokens && tier >= 3) {
                    continue;
                }
                for seed in SEED..SEED + trials {
                    let mut pool = field(tier);
                    Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
                    let enemy: Vec<_> = pool[..size]
                        .iter()
                        .enumerate()
                        .map(|(i, e)| e.unit(10 + i as u16))
                        .collect();
                    // Tier 1 has just ten heroes. In a full formation allow a
                    // mirror before reusing a donor or duplicating a teammate.
                    let allies: Vec<_> = pool[size..]
                        .iter()
                        .chain(&pool[..size])
                        .filter(|e| ![triple.hero, other.hero].contains(&e.hero))
                        .take(size - 1)
                        .enumerate()
                        .map(|(i, e)| e.unit(2 + i as u16))
                        .collect();
                    assert_eq!(allies.len(), size - 1);
                    for unit in &candidates {
                        let mut team = vec![unit.clone()];
                        team.extend_from_slice(&allies);
                        if (seed - SEED) % 2 == 1 {
                            team.rotate_left(1);
                        }
                        fights += 1;
                        if let Err(error) = fight([&team, &enemy], seed) {
                            failed += 1;
                            eprintln!(
                                "{error:?} T{tier} seed {seed} {} ×3 + {} {:?} vs {:?} {:?}",
                                triple.hero,
                                other.hero,
                                team.iter().map(|u| &u.body.hero).collect::<Vec<_>>(),
                                enemy.iter().map(|u| &u.body.hero).collect::<Vec<_>>(),
                                unit.graph.nodes
                            );
                        }
                    }
                }
            }
        }
    }
    println!("{size}v{size}: {layouts} layouts, {fights} fights, {failed} unfinished");
    assert_eq!(failed, 0);
}
