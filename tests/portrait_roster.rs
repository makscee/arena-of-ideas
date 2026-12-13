use arena_card_render::forge::{ForgeChain, ForgeReliefPlate};
use arena_of_ideas::grid_cards::{GridCatalog, SKELETON_TOKEN_ID};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

#[test]
fn approved_prints_have_unique_sources_and_dedicated_scenes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let records: Vec<Value> = serde_json::from_str(include_str!("../art/portraits.json")).unwrap();
    let balance: Value = serde_json::from_str(include_str!("../balance/cards.json")).unwrap();
    let recipes: Value =
        serde_json::from_str(include_str!("../assets/cards/forge_recipes.json")).unwrap();
    let mut sources = HashSet::new();
    let mut ids = HashSet::from([SKELETON_TOKEN_ID]);
    let cards = balance["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 50);
    assert_eq!(records.len(), cards.len());
    for (record, card) in records.iter().zip(cards) {
        let id = record["id"].as_str().unwrap();
        assert_eq!(record["number"], card["number"]);
        assert_eq!(record["color"], card["color"]);
        assert_eq!(
            id,
            card["name"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .replace(' ', "_")
        );
        assert!(sources.insert(record["url"].as_str().unwrap()), "{id}");
        assert!(ids.insert(id), "{id}");
        assert!(
            root.join(format!("art/refs/roster/{id}.jpg")).is_file(),
            "{id}"
        );
    }
    for def in GridCatalog::starter().cards {
        let key = def.portrait_recipe.as_deref().unwrap_or(&def.id);
        if ids.contains(def.id.as_str()) || ids.contains(key) {
            assert_eq!(key, def.id, "starter cards must not borrow a roster print");
        }
    }
    for id in ids {
        let recipe: ForgeChain = serde_json::from_value(recipes["cards"][id].clone()).unwrap();
        let path = format!("plates/{id}.png");
        assert!(recipe.subject.scene_plate, "{id}");
        assert_eq!(recipe.subject.plate_path.as_ref(), Some(&path));
        let png = std::fs::read(root.join("assets").join(path)).unwrap();
        ForgeReliefPlate::from_png_bytes(&png).unwrap();
    }
}
