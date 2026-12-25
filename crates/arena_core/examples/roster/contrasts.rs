//! Extra tests for the directions missing in small formations.
//! Same-effect probes are controls, never shop templates.
use super::*;
use combat::{Kind, Report};

pub(super) fn control(key: &str, id: u16) -> Unit {
    let mut unit = entry("Planter").unit(id);
    let nodes = &mut unit.graph.nodes;
    nodes[0].key = key.into();
    if key == "death" {
        nodes[1].parent = Some((nodes[0].id, Direction::Down));
    }
    unit.validate().unwrap();
    unit
}

fn activated(r: &Report, beat: usize, id: u32) -> bool {
    r.replay.beats[beat]
        .waves
        .iter()
        .flatten()
        .any(|e| e.source == SourceId(id) && r.details[&e.id].kind == Kind::Activate)
}

// Every lineup before the earlier activation is identical in the two runs.
// An unfinished fight never supplies evidence for the comparison.
pub(super) fn contrasts() -> Value {
    let keys = POOL.iter().map(|e| e.trigger).collect::<BTreeSet<_>>();
    let mut found = BTreeMap::new();
    let mut limits = 0;
    for seed in SEED..SEED + 512 {
        let mut pool = POOL
            .iter()
            .filter(|e| e.hero != "Planter")
            .collect::<Vec<_>>();
        let mut rng = Rng::derive(seed, 186, 5);
        rng.shuffle(&mut pool);
        let mut team: Vec<_> = pool[..4]
            .iter()
            .enumerate()
            .map(|(i, e)| e.unit(i as u16 + 2))
            .collect();
        let pos = rng.gen_range(5);
        team.insert(pos, entry("Planter").unit(1));
        let enemy: Vec<_> = pool[4..9]
            .iter()
            .enumerate()
            .map(|(i, e)| e.unit(i as u16 + 10))
            .collect();
        let mut first = BTreeMap::new();
        for &key in &keys {
            team[pos] = control(key, 1);
            let r = match fight([&team, &enemy], seed) {
                Ok(r) => r,
                Err(combat::Error::LimitExceeded) => {
                    limits += 1;
                    continue;
                }
                Err(e) => panic!("Invalid control: {e:?}"),
            };
            let beat = (0..r.replay.beats.len()).find(|&i| activated(&r, i, 1));
            first.insert(key, beat.unwrap_or(usize::MAX));
        }
        for (&key, &time) in &first {
            for (&other, &t) in &first {
                if time < t {
                    found
                        .entry(format!("{key}>{other}"))
                        .or_insert((seed, time + 1));
                }
            }
        }
    }
    json!({"first":found,"limits":limits})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_target_in_both_directions() {
        let results = contrasts();
        assert_eq!(results["limits"], 0);
        let keys = POOL.iter().map(|e| e.trigger).collect::<BTreeSet<_>>();
        // These events need a preceding wound in many setups. Compare individual
        // waves below instead of inferring dominance from the first activation.
        for a in &keys {
            for b in &keys {
                if a == b
                    || matches!(
                        (*a, *b),
                        ("strike", "hurt")
                            | (
                                "falls" | "shatter" | "recovery" | "arrive" | "join",
                                "wound"
                            )
                    )
                {
                    continue;
                }
                assert!(!results["first"][format!("{a}>{b}")].is_null(), "{a}>{b}");
            }
        }
        for (key, front, support, foe, beat) in [
            ("falls", "Ritualist", "Physician", "Physician", 3),
            ("join", "Planter", "Nurse", "Vixen", 3),
            ("arrive", "Vixen", "Nurse", "Planter", 3),
            ("recovery", "Physician", "Nurse", "Vixen", 3),
            ("shatter", "Physician", "Protector", "Vixen", 4),
        ] {
            let team = [
                entry(front).unit(2),
                entry(support).unit(3),
                control(key, 4),
                control("wound", 5),
            ];
            let enemy = [entry(foe).unit(10), entry("Bat").unit(11)];
            let report = fight([&team, &enemy], SEED).unwrap();
            assert!(
                activated(&report, beat - 1, 4) && !activated(&report, beat - 1, 5),
                "{key} on beat {beat}"
            );
        }
        // Both grant Thorns on turn one. Protector shields their next strike.
        for key in ["strike", "hurt"] {
            let mut focus = control(key, 4);
            focus.graph.nodes[1].key = "thorn".into();
            let mut foe = entry("Wizard").unit(10);
            foe.body.health = 6;
            foe.body.power = 1;
            let r = fight(
                [
                    &[focus, entry("Protector").unit(3)],
                    &[foe, entry("Vixen").unit(11)],
                ],
                SEED,
            )
            .unwrap();
            let cast = (0..r.frames.len()).any(|i| r.frames[i].turn == 2 && activated(&r, i, 4));
            assert_eq!(cast, key == "strike");
        }
    }
}
