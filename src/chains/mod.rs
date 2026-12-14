//! Local 4×3 tabletop. No dependencies on saved grids or the async game.
mod app;
mod battle_ui;
mod journal;
pub mod model;
pub mod render;
mod shop_ui;
mod walk;
pub use app::launch;
pub use journal::replay;
