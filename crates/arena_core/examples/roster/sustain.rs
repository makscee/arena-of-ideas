//! Same body, partner, layout and 10g cost. Change only which donor has three copies.
use super::*;

fn combine(body: &str, support: &str, support_triple: bool, slot: u16) -> Unit {
    let mut host = entry(body).unit(slot);
    let mut donor = entry(support).unit(slot + 20);
    for _ in 0..2 {
        if support_triple {
            donor.stack(support).unwrap();
        } else {
            host.stack(body).unwrap();
        }
    }
    let mut f = Fusion::new(&host, &donor).unwrap();
    let root = host.graph.nodes[0].id;
    let effect = donor.donors[0].node;
    if body == "Passer" {
        f.clear();
        f.place(effect, root, Direction::Right).unwrap();
        f.place(host.donors[0].node, effect, Direction::Up).unwrap();
    } else {
        f.place(effect, root, Direction::Up).unwrap();
    }
    f.confirm().unwrap()
}

pub(super) fn compare() -> Vec<Value> {
    let mut rows = vec![];
    let burst = combine("Passer", "Digger", false, 10);
    for (host, support) in [
        ("Deceptor", "Protector"),
        ("Injector", "Guardian"),
        ("Vixen", "Nurse"),
        ("Digger", "Nurse"),
    ] {
        let tier = entry(host).tier.max(entry(support).tier);
        for triple in [true, false] {
            let unit = combine(host, support, triple, 1);
            let mut random = Stats::default();
            let mut counter = Stats::default();
            for seed in SEED..SEED + N {
                let mut pool = field(tier);
                Rng::derive(seed, 186, tier.into()).shuffle(&mut pool);
                let mut allies = pool[3..]
                    .iter()
                    .filter(|e| ![host, support].contains(&e.hero));
                let team = [
                    unit.clone(),
                    allies.next().unwrap().unit(2),
                    allies.next().unwrap().unit(3),
                ];
                let enemy = [pool[0].unit(10), pool[1].unit(11), pool[2].unit(12)];
                random.record(&fight([&team, &enemy], seed).unwrap(), SourceId(1));
                let mut back = pool
                    .iter()
                    .filter(|e| !["Passer", "Digger"].contains(&e.hero));
                let opposition = [
                    burst.clone(),
                    back.next().unwrap().unit(11),
                    back.next().unwrap().unit(12),
                ];
                counter.record(&fight([&team, &opposition], seed).unwrap(), SourceId(1));
            }
            rows.push(
                json!({"host":host,"support":support,"floor":FLOORS[usize::from(tier-1)],
                "triple":if triple{support}else{host},"random":random,"counter":counter}),
            );
        }
    }
    rows
}
