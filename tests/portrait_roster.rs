use arena_card_render::forge::{ForgeChain, ForgeReliefPlate};
use arena_print_tools::grid_cards::{GridCatalog, SKELETON_TOKEN_ID};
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

#[test]
fn both_codices_have_legible_pairs_and_live_depth() {
    use arena_card_render::{
        forge::ForgeSession, grid::bake_grid_chrome_cached, schema::PaletteFile, text::FontPack,
    };
    use arena_print_tools::codex::{PrintPair, collection};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let recipes: Value =
        serde_json::from_str(include_str!("../assets/cards/forge_recipes.json")).unwrap();
    let palettes: PaletteFile =
        serde_json::from_str(include_str!("../assets/cards/palettes.json")).unwrap();
    let fonts = FontPack::from_bytes(
        include_bytes!("../assets/fonts/PTSerif-Bold.ttf"),
        include_bytes!("../assets/fonts/PTSerif-Regular.ttf"),
        include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf"),
    )
    .unwrap();
    let mut session = ForgeSession::default();
    let pairs = collection();
    assert_eq!(pairs.len(), 51);
    let game = GridCatalog::starter();
    let mut checked = HashSet::new();
    for pair in pairs
        .into_iter()
        .chain(game.cards.iter().map(PrintPair::from_game))
    {
        let id = &pair.base.id;
        assert_eq!(id, &pair.golden.id);
        assert!(pair.golden.golden && !pair.base.golden);
        assert_ne!(pair.base.idea[0].t, pair.golden.idea[0].t, "{id}");
        for spec in [&pair.base, &pair.golden] {
            let chrome = bake_grid_chrome_cached(spec, &palettes, &fonts, 0.);
            assert!(
                !chrome.text_overflow,
                "overflow on {id}, golden={}",
                spec.golden
            );
        }
        if !checked.insert(pair.recipe.clone()) {
            continue;
        }
        let chain: ForgeChain =
            serde_json::from_value(recipes["cards"][&pair.recipe].clone()).unwrap();
        let data = std::fs::read(root.join(chain.subject.plate_path.as_ref().unwrap())).unwrap();
        session.set_relief_plate(ForgeReliefPlate::from_png_bytes(&data).unwrap());
        let rest = session.render_rgba(&chain, 0.).0.to_vec();
        let tilted = session
            .render_inspect_tilted_rgba(&chain, [0.85, -0.6], 0.)
            .0;
        assert!(rest != tilted, "flat plate on {id}");
    }
}
