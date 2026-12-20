use serde_json::Value;
use std::collections::{HashMap, HashSet};

const AUDIT_JSON: &str = include_str!("../assets/data/audit_2024.json");
const HEROES_JSON: &str = include_str!("../assets/data/heroes.json");

#[test]
fn audit_2024_accounts_for_all_101_heroes_and_components() {
    let audit: Value = serde_json::from_str(AUDIT_JSON).expect("audit_2024.json must be valid JSON");
    assert_eq!(audit["version"], 1);

    let heroes = audit["heroes"]
        .as_array()
        .expect("audit_2024.json must contain heroes array");
    assert_eq!(heroes.len(), 101, "all 101 original 2024 heroes must be audited");

    let houses = audit["houses"]
        .as_array()
        .expect("audit_2024.json must contain houses array");
    assert_eq!(houses.len(), 17, "all 17 original 2024 houses must be extracted");

    let mut seen_names = HashSet::new();
    let mut bucket_counts = HashMap::from([("A", 0usize), ("B", 0usize), ("C", 0usize)]);

    let req_triggers: HashSet<&str> = audit["required_components"]["triggers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    let req_targets: HashSet<&str> = audit["required_components"]["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    let req_effects: HashSet<&str> = audit["required_components"]["effects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();

    let visuals_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/visuals");

    for hero in heroes {
        let name = hero["name"].as_str().expect("hero name");
        assert!(seen_names.insert(name), "duplicate hero name in audit: {name}");

        let visual = hero["visual"].as_str().expect("visual filename");
        assert!(
            visuals_dir.join(visual).is_file(),
            "missing visual file {visual} for {name}"
        );

        let bucket = hero["bucket"].as_str().expect("bucket");
        *bucket_counts
            .get_mut(bucket)
            .unwrap_or_else(|| panic!("invalid bucket {bucket} for {name}")) += 1;

        match bucket {
            "A" => {
                assert!(hero["rebuild"].is_object(), "{name}: Bucket A must have rebuild mapping");
                assert!(
                    hero["adaptation_diff"].as_array().unwrap().is_empty(),
                    "{name}: Bucket A must have empty adaptation_diff"
                );
                assert!(hero["conflict_reason"].is_null());
            }
            "B" => {
                assert!(hero["rebuild"].is_object(), "{name}: Bucket B must have rebuild mapping");
                assert!(
                    !hero["adaptation_diff"].as_array().unwrap().is_empty(),
                    "{name}: Bucket B must log explicit adaptation_diff"
                );
                assert!(hero["conflict_reason"].is_null());
            }
            "C" => {
                assert!(hero["rebuild"].is_null(), "{name}: Bucket C must not invent rebuild mapping");
                assert!(
                    !hero["conflict_reason"].as_str().unwrap_or("").is_empty(),
                    "{name}: Bucket C must state conflict_reason"
                );
                assert!(
                    !hero["conflict_categories"].as_array().unwrap().is_empty(),
                    "{name}: Bucket C must list conflict_categories"
                );
            }
            _ => unreachable!(),
        }

        if let Some(rb) = hero["rebuild"].as_object() {
            let trig = rb["trigger"].as_str().unwrap();
            let targ = rb["target"].as_str().unwrap();
            let eff = rb["effect"]["name"].as_str().unwrap();
            assert!(req_triggers.contains(trig), "{name}: trigger {trig} missing from required_components");
            assert!(req_targets.contains(targ), "{name}: target {targ} missing from required_components");
            assert!(req_effects.contains(eff), "{name}: effect {eff} missing from required_components");
        }
    }

    assert_eq!(audit["summary"]["total_heroes"].as_u64(), Some(101));
    assert_eq!(audit["summary"]["bucket_a"].as_u64(), Some(bucket_counts["A"] as u64));
    assert_eq!(audit["summary"]["bucket_b"].as_u64(), Some(bucket_counts["B"] as u64));
    assert_eq!(audit["summary"]["bucket_c"].as_u64(), Some(bucket_counts["C"] as u64));

    // Preserve audit_2024.json as historical evidence of all 101 original heroes and 17 houses,
    // and validate the expanded 93-hero approved playtest pool (36 unchanged + 4 changed + 53 added,
    // 8 explicitly held, 9 approved Tier 1 heroes unchanged).
    let held_8: HashSet<&str> = [
        "Guardian",
        "King",
        "Keeper",
        "Enhancer",
        "Fruiter",
        "Master",
        "Bloodthinner",
        "Harvest",
    ]
    .into_iter()
    .collect();
    let changed_4: HashSet<&str> = ["Hag", "Ruin", "Pathologist", "Leech"]
        .into_iter()
        .collect();

    let pool_file: Value = serde_json::from_str(HEROES_JSON).expect("heroes.json must be valid JSON");
    let by_name: HashMap<&str, &Value> = heroes
        .iter()
        .map(|h| (h["name"].as_str().unwrap(), h))
        .collect();
    let pool_heroes = pool_file["heroes"].as_array().unwrap();
    assert_eq!(
        pool_heroes.len(),
        93,
        "heroes.json must contain the 93 approved playtest heroes"
    );
    let mut ported_names = HashSet::new();
    let mut tier1_count = 0usize;
    for rec in pool_heroes {
        let name = rec["name"].as_str().unwrap();
        assert!(ported_names.insert(name), "duplicate hero {name} in heroes.json");
        assert!(
            !held_8.contains(name),
            "held hero {name} must stay out of heroes.json"
        );
        let ah = by_name
            .get(name)
            .unwrap_or_else(|| panic!("ported hero {name} missing from audit_2024.json"));
        assert_eq!(
            ah["house"].as_str().unwrap(),
            rec["house"].as_str().unwrap(),
            "{name}: house must match 2024 source"
        );
        let tier = rec["tier"].as_u64().unwrap();
        if tier == 1 {
            assert_eq!(
                ah["approved_tier1"],
                Value::Bool(true),
                "Tier 1 stays restricted to the 9 approved Tier 1 heroes ({name})"
            );
            tier1_count += 1;
        }
        // The 36 unchanged baseline heroes keep their exact audit_2024 Bucket A/B components.
        let bucket = ah["bucket"].as_str().unwrap();
        if matches!(bucket, "A" | "B") && !changed_4.contains(name) {
            assert_eq!(ah["rebuild"]["trigger"], rec["trigger"], "{name}: trigger mismatch");
            assert_eq!(ah["rebuild"]["target"], rec["target"], "{name}: target mismatch");
            let (eff_name, eff_val) = rec["effect"].as_object().unwrap().iter().next().unwrap();
            assert_eq!(
                ah["rebuild"]["effect"]["name"].as_str().unwrap(),
                eff_name,
                "{name}: effect name mismatch"
            );
            assert_eq!(
                &ah["rebuild"]["effect"]["value"], eff_val,
                "{name}: effect value mismatch"
            );
        }
    }
    assert_eq!(tier1_count, 9, "all 9 approved Tier 1 heroes must remain in Tier 1");
    for held in &held_8 {
        assert!(by_name.contains_key(held), "held hero {held} must remain in audit_2024.json");
        assert!(!ported_names.contains(held), "held hero {held} must stay out of heroes.json");
    }
    assert_eq!(ported_names.len() + held_8.len(), 101);
    assert!(ported_names.contains("Spore"));
    // Verify the 4 approved baseline changes explicitly.
    let pool = arena::tier_one::HeroPool::default_pool();
    assert_eq!(pool.get("Hag").unwrap().target, arena::tier_one::Target::AllUnits);
    assert_eq!(pool.get("Ruin").unwrap().target, arena::tier_one::Target::AllUnits);
    assert_eq!(
        pool.get("Pathologist").unwrap().target,
        arena::tier_one::Target::TwoDamagedAllies
    );
    assert_eq!(
        pool.get("Leech").unwrap().trigger,
        arena::tier_one::Trigger::AfterStrike
    );
}
