//! Shared library for Arena of Ideas (`arena-of-ideas` & `arena_server`).
//!
//! Exposes the frozen 3×3 Flip-Reveal Chain Grid modules ([`grid_cards`], [`grid_combat`],
//! [`grid_run`]) alongside the transitional legacy modules ([`battle`], [`cards`], [`run`],
//! [`async_pvp`]) scheduled for rewire/removal in Slices 2 & 3 (`makscee/games#50`).

pub mod grid_cards;
pub mod grid_combat;
pub mod grid_run;

#[allow(dead_code)]
pub mod rich_text;

#[allow(dead_code)]
pub mod battle;

#[allow(dead_code)]
pub mod cards;

#[allow(dead_code)]
pub mod run;

pub mod async_pvp;
