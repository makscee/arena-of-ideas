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

    // Verify every approved Tier 1 hero in heroes.json matches audit_2024.json.
    let t1_file: Value = serde_json::from_str(HEROES_JSON).expect("heroes.json must be valid JSON");
    let by_name: HashMap<&str, &Value> = heroes
        .iter()
        .map(|h| (h["name"].as_str().unwrap(), h))
        .collect();
    for rec in t1_file["heroes"].as_array().unwrap() {
        let name = rec["name"].as_str().unwrap();
        let ah = by_name
            .get(name)
            .unwrap_or_else(|| panic!("approved Tier 1 hero {name} missing from audit_2024.json"));
        assert_eq!(ah["approved_tier1"], Value::Bool(true));
        assert_eq!(ah["rebuild"]["trigger"], rec["trigger"]);
        assert_eq!(ah["rebuild"]["target"], rec["target"]);
        let (eff_name, eff_val) = rec["effect"].as_object().unwrap().iter().next().unwrap();
        assert_eq!(ah["rebuild"]["effect"]["name"].as_str().unwrap(), eff_name);
        assert_eq!(&ah["rebuild"]["effect"]["value"], eff_val);
    }
}
