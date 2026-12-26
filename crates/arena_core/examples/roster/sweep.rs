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

// Grow a 3v3 lineup without reusing any donor on the same side. Each new
// triple pays for its own fusion. Try another donor if no port accepts it.
fn extended_team(rng: &mut Rng, base: u16, count: usize) -> Option<Vec<Unit>> {
    let mut pool = field(4);
    rng.shuffle(&mut pool);
    let mut available = pool
        .into_iter()
        .enumerate()
        .map(|(i, e)| e.unit(base + i as u16));
    let mut line = vec![];
    for _ in 0..3 {
        let mut unit = available.next()?;
        for mut donor in available.by_ref() {
            let hero = donor.body.hero.clone();
            for _ in 0..2 {
                donor.stack(&hero).unwrap();
            }
            let Ok(mut f) = Fusion::new(&unit, &donor) else {
                continue;
            };
            let mut ports = vec![];
            for node in &unit.graph.nodes {
                for output in graph::outputs(&node.key).unwrap() {
                    ports.push((node.id, output.direction));
                }
            }
            rng.shuffle(&mut ports);
            if ports
                .into_iter()
                .any(|(id, d)| f.place(donor.donors[0].node, id, d).is_ok())
            {
                unit = f.confirm().unwrap();
                if unit.donors.len() == count {
                    break;
                }
            }
        }
        if unit.donors.len() != count {
            return None;
        }
        line.push(unit);
    }
    Some(line)
}

pub(super) fn extended() {
    let mut failed = 0;
    for seed in 0..30_000 {
        let mut rng = Rng::derive(seed, 186, 9);
        let count = 3 + (seed % 2) as usize;
        // A full graph can have no compatible port left. Redraw the team.
        let mut draw = |base| {
            (0..100)
                .find_map(|_| extended_team(&mut rng, base, count))
                .unwrap()
        };
        let team = draw(1);
        let enemy = draw(101);
        if let Err(e) = fight([&team, &enemy], seed) {
            failed += 1;
            eprintln!(
                "{e:?} seed {seed} {count} donors: {:?} vs {:?}",
                team, enemy
            );
        }
    }
    println!("30,000 three- and four-donor fights, {failed} unfinished");
    assert_eq!(failed, 0);
}
