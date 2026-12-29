//! Exercise ordinary starts, legal fusion geometry and state transitions for a trial.
use arena_alchemy::*;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::PathBuf};
fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("trial directory"));
    let c = Content::load_trial(&fs::read_to_string(dir.join("content.json")).unwrap()).unwrap();
    if std::env::args().nth(2).as_deref() == Some("--tower") {
        Tower::load(&c, &fs::read_to_string(dir.join("tower.json")).unwrap()).unwrap();
        return;
    }
    let units: Vec<_> = c
        .heroes
        .iter()
        .enumerate()
        .map(|(i, h)| make(&c, i as u32 + 1, h))
        .collect();
    let mut fights = 0;
    let mut openers = BTreeMap::new();
    let mut routes = BTreeMap::new();
    let mut pairs = 0;
    for (i, u) in units.iter().enumerate() {
        let mut active = 0;
        let mut wins = 0;
        let mut draws = 0;
        let mut turns = 0;
        for (j, v) in units.iter().enumerate() {
            if c.heroes[i].tier == 1 && c.heroes[j].tier == 1 {
                for seed in [11402, 11403] {
                    let f = fight(
                        &c,
                        std::slice::from_ref(u),
                        std::slice::from_ref(v),
                        seed,
                        Log::Full,
                    );
                    let fast = fight(
                        &c,
                        std::slice::from_ref(u),
                        std::slice::from_ref(v),
                        seed,
                        Log::Result,
                    );
                    assert_eq!(
                        (f.winner, f.turns, f.biggest_hit),
                        (fast.winner, fast.turns, fast.biggest_hit)
                    );
                    let used=f.events.iter().any(|e|matches!(&e.kind,EventKind::Node{unit,targets,fizzle:false,..} if unit=="A1" && !targets.is_empty()));
                    active += used as usize;
                    wins += (f.winner == Winner::A) as usize;
                    draws += (f.winner == Winner::Draw) as usize;
                    turns += f.turns;
                    fights += 1;
                }
            }
            assert!(!can_fuse(&c, u, v));
            let (mut a, mut b) = (u.clone(), v.clone());
            a.battles = 1;
            assert!(!can_fuse(&c, &a, &b));
            b.battles = 1;
            if !can_fuse(&c, &a, &b) {
                continue;
            }
            let merged = fuse(&c, &a, &b, a.trigger).unwrap();
            merged.validate(&c).unwrap();
            pairs += 1;
            // Directly enumerate empty physical attachment points, including
            // the blocked return to the origin and dynamic Source restrictions.
            for arrow in a.open(&c) {
                if arrow.from != Some(a.id) || !arrow.free {
                    continue;
                }
                let Ok(m) = merged.move_ability(
                    &c,
                    b.id,
                    Place::Arrow {
                        from: Some(a.id),
                        dir: arrow.dir,
                    },
                ) else {
                    continue;
                };
                let view = m.view(&c);
                let child = view.nodes.iter().find(|n| n.node.key == b.id).unwrap();
                let likes = c.abilities[&child.node.ability].likes;
                if (likes == Affinity::Any || likes == child.reach.side)
                    && !(a.trigger == Trigger::Start && child.reach.who == Target::Source)
                {
                    let key = format!("{:?}→{:?}", a.nodes[0].ability, b.nodes[0].ability);
                    routes
                        .entry(key)
                        .or_insert(json!([u.looks[0], v.looks[0], arrow.dir]));
                }
            }
        }
        if c.heroes[i].tier == 1 {
            openers.insert(
                &u.looks[0],
                json!({"fired":active,"wins":wins,"draws":draws,"turns":turns}),
            );
        }
    }
    let file = dir.join("tower.json");
    if file.exists() {
        Tower::load(&c, &fs::read_to_string(file).unwrap()).unwrap();
    }
    let out = json!({"rules_version":c.rules_version,"fingerprint":c.fingerprint(),"fights":fights,"openers":openers,"fusions":pairs,"routes":routes});
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
