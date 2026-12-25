//! Exercise every legal 10g placement at unlock. Carry Treant and Plague
//! into the late pools too, where new observers can create reaction loops.
use super::*;

pub(super) fn run() {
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
                for seed in SEED..SEED + 32 {
                    let mut pool = field(tier);
                    Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
                    let enemy = [pool[0].unit(10), pool[1].unit(11), pool[2].unit(12)];
                    let mut rest = pool[3..]
                        .iter()
                        .filter(|e| ![triple.hero, other.hero].contains(&e.hero));
                    let allies = [rest.next().unwrap().unit(2), rest.next().unwrap().unit(3)];
                    for unit in &candidates {
                        let mut team = [unit.clone(), allies[0].clone(), allies[1].clone()];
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
                                team.each_ref().map(|u| &u.body.hero),
                                enemy.each_ref().map(|u| &u.body.hero),
                                unit.graph.nodes
                            );
                        }
                    }
                }
            }
        }
    }
    println!("{layouts} layouts, {fights} fights, {failed} unfinished");
    assert_eq!(failed, 0);
}
