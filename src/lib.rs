//! Shared library for Arena of Ideas (`arena-of-ideas` & `arena_server`).
//!
//! Exposes the 3×3 Flip-Reveal Chain Grid modules ([`grid_cards`], [`grid_combat`],
//! [`grid_lint`], [`grid_run`]) and the rewired [`async_pvp`] backend (`makscee/games#50`).

pub mod async_pvp;
pub mod battle_playback;
pub mod campaign;
pub mod grid_cards;
pub mod grid_combat;
pub mod grid_lint;
pub mod grid_run;

#[allow(dead_code)]
pub mod rich_text;
pub mod codex;
pub mod chains;
