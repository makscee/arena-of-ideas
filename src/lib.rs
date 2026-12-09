//! Shared Pure Mode engine and Async PvP library for Arena of Ideas (`arena-of-ideas` & `arena_server`).
//!
//! Exposes the Bevy-free deterministic battle engine ([`battle`]), 12-round run engine ([`run`]),
//! and Async PvP wire protocol, HTTP+SQLite server, and offline-capable client ([`async_pvp`]).

#[allow(dead_code)]
// engine's wider vocabulary (Empower, Thorns, Buff…) is exercised by tests & Slice 4
pub mod battle;

#[allow(dead_code)]
pub mod rich_text;

#[allow(dead_code)]
pub mod cards;

#[allow(dead_code)]
// Pure Mode Run Engine (slice #29); wired into Bevy in slice #30 & Async PvP in slice #31
pub mod run;

pub mod async_pvp;

pub mod outworld;

pub mod core_cards;
pub mod core_combat;
pub mod core_run;
pub mod core_sim;
