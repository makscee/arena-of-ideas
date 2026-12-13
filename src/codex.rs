//! Print data only. The approved sheet includes Tier IV and must never enter the
//! simulation as cards with empty effect lists.
use crate::grid_cards::{GridCardDef, GridCatalog};
use arena_card_render::{grid::GridCardSpec, schema::RichRun};
use serde::Deserialize;

#[derive(Clone, Debug)]
pub struct PrintPair {
    pub base: GridCardSpec,
    pub golden: GridCardSpec,
    pub recipe: String,
}

impl PrintPair {
    pub fn from_game(def: &GridCardDef) -> Self {
        Self {
            base: build_grid_card_spec(def, 1, false, false),
            golden: build_grid_card_spec(def, 3, false, false),
            recipe: def
                .portrait_recipe
                .clone()
                .unwrap_or_else(|| def.id.clone()),
        }
    }
}

#[derive(Deserialize)]
struct Sheet {
    cards: Vec<Design>,
}
#[derive(Deserialize)]
struct Design {
    name: String,
    color: String,
    tier: String,
    base: String,
    golden: String,
}

pub fn collection() -> Vec<PrintPair> {
    let sheet: Sheet = serde_json::from_str(include_str!("../balance/cards.json")).unwrap();
    let mut pairs = Vec::new();
    for card in sheet.cards {
        let id = card.name.to_lowercase().replace(' ', "_");
        let color = card.color.to_lowercase();
        let spec = |golden, text| GridCardSpec {
            id: id.clone(),
            name: card.name.clone(),
            color: color.clone(),
            tier: card.tier.clone(),
            copies: if golden { 3 } else { 1 },
            golden,
            warded: false,
            sealed: false,
            is_shop_card: true,
            seed_offset: id.len() as f32 * 1.37,
            print_seed: print_seed(&id),
            author: Some("3×3 Chain Grid".into()),
            idea: vec![RichRun {
                t: text,
                style: "plain".into(),
                color: Some(color.clone()),
            }],
        };
        pairs.push(PrintPair {
            base: spec(false, card.base),
            golden: spec(true, card.golden),
            recipe: id,
        });
    }
    let catalog = GridCatalog::starter();
    pairs.push(PrintPair::from_game(catalog.card("skeleton").unwrap()));
    pairs
}

fn print_seed(id: &str) -> u64 {
    id.bytes()
        .fold(17u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64))
}
/// Builds the zero-stat [`GridCardSpec`] directly from a frozen [`GridCardDef`].
pub fn build_grid_card_spec(
    def: &GridCardDef,
    copies: u8,
    warded: bool,
    sealed: bool,
) -> GridCardSpec {
    let copies = copies.clamp(1, 3);
    let golden = copies >= 3;
    let print_seed = print_seed(&def.id);
    GridCardSpec {
        id: def.id.clone(),
        name: def.name.clone(),
        color: def.color.id().to_string(),
        tier: if def.is_token {
            "T".to_string()
        } else {
            def.tier.roman().to_string()
        },
        copies,
        golden,
        warded,
        sealed,
        is_shop_card: def.is_shop_card,
        seed_offset: (def.id.len() as f32) * 1.37,
        print_seed,
        author: Some("3×3 Chain Grid".to_string()),
        idea: vec![RichRun {
            t: def.printed_copy(golden).to_string(),
            style: "plain".to_string(),
            color: Some(def.color.id().to_string()),
        }],
    }
}
