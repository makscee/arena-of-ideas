//! Stubbed headless simulation CLI for the 3×3 Flip-Reveal Chain Grid (`makscee/games#50`).
//! Full 6-archetype Monte Carlo balance suite is implemented in Slice 4.

use arena_of_ideas::grid_cards::GridCatalog;
use arena_of_ideas::grid_combat::{GridBoardInput, GridSlotInput, simulate};

fn main() {
    let catalog = GridCatalog::starter();
    let mut you: GridBoardInput = Default::default();
    let mut enemy: GridBoardInput = Default::default();
    you[0] = Some(GridSlotInput::base("pyromancer"));
    you[4] = Some(GridSlotInput::base("sun_idol"));
    enemy[0] = Some(GridSlotInput::base("vampire"));
    enemy[4] = Some(GridSlotInput::base("venom_vial"));

    let trace = simulate(&catalog, &you, &enemy);
    println!(
        "arena_sim (Slice 1 stub; full Monte Carlo harness arrives in Slice 4): \
         starter_cards={} sample_outcome={:?} pairs={} frames={}",
        catalog.shop_cards().len(),
        trace.outcome,
        trace.pairs_resolved,
        trace.frames.len()
    );
}
