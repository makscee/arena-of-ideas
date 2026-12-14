//! Arena's local game lives in [`chains`]. The grid modules support the existing
//! online protocol, campaign simulations and card authoring tools.

pub mod async_pvp;
pub mod campaign;
pub mod grid_cards;
pub mod grid_combat;
pub mod grid_lint;
pub mod grid_run;

#[allow(dead_code)]
pub mod rich_text;
pub mod codex;
pub mod layout;
pub mod materials;
pub mod chains;
