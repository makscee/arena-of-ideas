//! Async PvP backend, shared wire protocol, deterministic contender scoring, and offline-capable
//! client for Arena of Ideas v6 Pure Mode (mission games#26, slice #31).
//!
//! Modules:
//! - [`protocol`]: Shared JSON wire schema (`PlayerBoardSnapshot`, `ChampionRecord`, `GhostRecord`,
//!   `ContenderRecord`, DTOs) and pure-Rust UTC day-key helpers.
//! - [`seed`]: Pure-Rust default Pure Mode `CardCatalog`, Day-0 Daily Champion, and deterministic
//!   seeded R1–R11 bot ghosts.
//! - [`scoring`]: Deterministic Round 12 Crown verification & pairwise round-robin Contender ranking.
//! - [`store`]: Thread-safe SQLite-backed [`AsyncPvpService`] managing locked 24h Daily Champions,
//!   blind R1–R11 ghost pools, Contender Pools, and nightly coronation rollover.
//! - [`http_server`]: Lightweight `tiny_http` JSON server exposing [`AsyncPvpService`].
//! - [`client`]: [`AsyncArenaClient`] with HTTP transport and transparent deterministic offline fallback.

pub mod client;
pub mod http_server;
pub mod protocol;
pub mod scoring;
pub mod seed;
pub mod store;

pub use client::{AsyncArenaClient, TransportMode};
pub use http_server::{AsyncPvpServerHandle, DEFAULT_BIND_ADDR, serve_blocking};
pub use protocol::{
    AsyncPvpError, ChampionRecord, ChampionResponse, ContenderRecord, ContendersResponse,
    CoronationRequest, CoronationResponse, CrownSubmitRequest, CrownSubmitResponse,
    DEFAULT_PLAYER_TAG, ErrorBody, FetchGhostResponse, GhostRecord, GhostSource, HealthResponse,
    PinnedRunContext, PlayerBoardSnapshot, SubmitGhostRequest, SubmitGhostResponse,
    current_utc_day_key, next_utc_day_key, normalize_player_tag, now_unix_secs, parse_utc_day_key,
    prev_utc_day_key, shift_utc_day_key, utc_day_key_from_unix,
};
pub use scoring::{ContenderInput, CrownVerification, rank_contenders, verify_crown_victory};
pub use seed::{default_pure_catalog, seeded_daily_champion, seeded_ghost_for_round};
pub use store::{AsyncPvpService, ClockFn};
