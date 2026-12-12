//! Async PvP backend, 3×3 `GridBoardSnapshot` wire protocol, immutable `card_archive`,
//! pool-versioned ghost matchmaking, deterministic Round 8 Crown verification & Contender ranking,
//! and offline-capable client for Arena of Ideas 3×3 Flip-Reveal Chain Grid (`makscee/games#50`).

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
    DEFAULT_PLAYER_TAG, DEFAULT_POOL_VERSION, ErrorBody, FetchGhostResponse, GhostRecord,
    GhostSource, GridBoardSnapshot, HealthResponse, MIN_PLAYER_GHOSTS_FOR_ROTATION,
    PinnedRunContext, SubmitGhostRequest, SubmitGhostResponse, current_utc_day_key,
    next_utc_day_key, normalize_player_tag, now_unix_secs, parse_utc_day_key, prev_utc_day_key,
    shift_utc_day_key, utc_day_key_from_unix,
};
pub use scoring::{ContenderInput, CrownVerification, rank_contenders, verify_crown_victory};
pub use seed::{
    ARCHETYPE_BOTS, DEFAULT_TABLETOP_DAY_KEY, TabletopOpponent, default_grid_catalog,
    default_tabletop_champion_board, seeded_archetype_ghosts, seeded_daily_champion,
    seeded_ghost_for_round, tabletop_opponent_for_round, tabletop_pinned_champion,
};
pub use store::{AsyncPvpService, ClockFn};
