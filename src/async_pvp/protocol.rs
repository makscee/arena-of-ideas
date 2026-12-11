//! Shared Async PvP wire schema, 3×3 `GridBoardSnapshot` validation, pool versioning,
//! and UTC day-key helpers (`makscee/games#50` §5, Slice 2 `makscee/games#52`).
//!
//! Pure Rust, zero Bevy dependencies — consumed directly by `arena_server`, `AsyncArenaClient`,
//! and the Bevy 3×3 tabletop.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::grid_cards::GridCatalog;
use crate::grid_combat::{BattleOutcome, GridBoardInput};
use crate::grid_run::{GridRunState, MAX_ROUNDS, RunError, unlocked_shop_tier};

/// Default active pool version for the 27-card 3×3 Flip-Reveal Chain Grid starter roster.
pub const DEFAULT_POOL_VERSION: &str = "grid-v1";
/// Fresh rotations with fewer than 20 player ghosts auto-seed deterministic archetype bot ghosts.
pub const MIN_PLAYER_GHOSTS_FOR_ROTATION: usize = 20;
/// Default player tag when none or blank is supplied.
pub const DEFAULT_PLAYER_TAG: &str = "Wanderer";
/// Maximum character length for a player tag/handle.
pub const MAX_PLAYER_TAG_LEN: usize = 32;

/// Structured errors returned by Async PvP validation, storage, and client transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsyncPvpError {
    InvalidRound {
        round: u32,
        min: u32,
        max: u32,
    },
    EmptyBoard,
    EmptyPoolVersion,
    UnknownPoolVersion(String),
    UnknownCard(String),
    TokenCardDisallowed(String),
    CardTierLocked {
        card_id: String,
        card_tier: u8,
        unlocked_tier: u8,
        round: u32,
    },
    PoolVersionMismatch {
        expected: String,
        got: String,
    },
    InvalidDayKey(String),
    ChampionMismatch {
        day_key: String,
        expected_id: String,
        got_id: String,
    },
    NotFound(String),
    Storage(String),
    Transport(String),
    BadRequest(String),
}

impl fmt::Display for AsyncPvpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AsyncPvpError::InvalidRound { round, min, max } => {
                write!(f, "invalid round {round} (expected {min}..={max})")
            }
            AsyncPvpError::EmptyBoard => write!(f, "3×3 board snapshot must contain at least one card"),
            AsyncPvpError::EmptyPoolVersion => write!(f, "pool_version must be non-empty"),
            AsyncPvpError::UnknownPoolVersion(v) => write!(f, "unknown pool_version '{v}'"),
            AsyncPvpError::UnknownCard(id) => write!(f, "unknown card '{id}'"),
            AsyncPvpError::TokenCardDisallowed(id) => {
                write!(f, "non-shop token card '{id}' cannot be placed in a board snapshot")
            }
            AsyncPvpError::CardTierLocked {
                card_id,
                card_tier,
                unlocked_tier,
                round,
            } => write!(
                f,
                "card '{card_id}' (Tier {card_tier}) is locked on round {round} (max Tier {unlocked_tier})"
            ),
            AsyncPvpError::PoolVersionMismatch { expected, got } => write!(
                f,
                "pool_version mismatch: expected '{expected}', got '{got}'"
            ),
            AsyncPvpError::InvalidDayKey(k) => {
                write!(f, "invalid UTC day_key '{k}' (expected YYYY-MM-DD)")
            }
            AsyncPvpError::ChampionMismatch {
                day_key,
                expected_id,
                got_id,
            } => write!(
                f,
                "champion mismatch for {day_key}: locked champion is '{expected_id}', got '{got_id}'"
            ),
            AsyncPvpError::NotFound(msg) => write!(f, "not found: {msg}"),
            AsyncPvpError::Storage(msg) => write!(f, "storage error: {msg}"),
            AsyncPvpError::Transport(msg) => write!(f, "transport error: {msg}"),
            AsyncPvpError::BadRequest(msg) => write!(f, "bad request: {msg}"),
        }
    }
}

impl std::error::Error for AsyncPvpError {}

impl From<RunError> for AsyncPvpError {
    fn from(err: RunError) -> Self {
        match err {
            RunError::UnknownCard(id) => AsyncPvpError::UnknownCard(id),
            other => AsyncPvpError::BadRequest(other.to_string()),
        }
    }
}

/// Normalizes a player handle/tag (trims whitespace, removes control characters, caps length).
pub fn normalize_player_tag(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_PLAYER_TAG_LEN)
        .collect();
    if cleaned.is_empty() {
        DEFAULT_PLAYER_TAG.to_string()
    } else {
        cleaned
    }
}

/// Serializable 3×3 Async PvP board snapshot (`0..8`: TL, TM, TR, ML, CENTER, MR, BL, BM, BR),
/// pinned to a `pool_version` and round (`1..=8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridBoardSnapshot {
    pub round: u32,
    pub pool_version: String,
    pub slots: GridBoardInput,
    pub player_tag: String,
}

impl GridBoardSnapshot {
    /// Builds a validated [`GridBoardSnapshot`] from an active [`GridRunState`].
    pub fn from_run(
        run: &GridRunState,
        pool_version: impl Into<String>,
        player_tag: impl Into<String>,
    ) -> Result<Self, AsyncPvpError> {
        let out = Self {
            round: run.round,
            pool_version: pool_version.into(),
            slots: run.to_battle_input(),
            player_tag: normalize_player_tag(&player_tag.into()),
        };
        out.validate_for_range(&run.catalog, 1, MAX_ROUNDS)
    }

    /// Builds a validated [`GridBoardSnapshot`] directly from a 3×3 [`GridBoardInput`].
    pub fn from_slots(
        round: u32,
        pool_version: impl Into<String>,
        slots: GridBoardInput,
        catalog: &GridCatalog,
        player_tag: impl Into<String>,
    ) -> Result<Self, AsyncPvpError> {
        let out = Self {
            round,
            pool_version: pool_version.into(),
            slots,
            player_tag: normalize_player_tag(&player_tag.into()),
        };
        out.validate_for_range(catalog, 1, MAX_ROUNDS)
    }

    /// Number of occupied slots on the 3×3 grid (`0..=9`).
    pub fn card_count(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// Validates round bounds, pool_version, non-emptiness, known non-token card IDs, and tier unlocks.
    pub fn validate_for_range(
        &self,
        catalog: &GridCatalog,
        min_round: u32,
        max_round: u32,
    ) -> Result<Self, AsyncPvpError> {
        if self.round < min_round || self.round > max_round {
            return Err(AsyncPvpError::InvalidRound {
                round: self.round,
                min: min_round,
                max: max_round,
            });
        }
        let pv = self.pool_version.trim();
        if pv.is_empty() {
            return Err(AsyncPvpError::EmptyPoolVersion);
        }
        if self.card_count() == 0 {
            return Err(AsyncPvpError::EmptyBoard);
        }
        let unlocked = unlocked_shop_tier(self.round);
        for slot in self.slots.iter().flatten() {
            let def = catalog
                .card(&slot.card_id)
                .ok_or_else(|| AsyncPvpError::UnknownCard(slot.card_id.clone()))?;
            if def.is_token {
                return Err(AsyncPvpError::TokenCardDisallowed(slot.card_id.clone()));
            }
            if def.tier > unlocked {
                return Err(AsyncPvpError::CardTierLocked {
                    card_id: slot.card_id.clone(),
                    card_tier: def.tier.num(),
                    unlocked_tier: unlocked.num(),
                    round: self.round,
                });
            }
        }
        Ok(Self {
            round: self.round,
            pool_version: pv.to_string(),
            slots: self.slots.clone(),
            player_tag: normalize_player_tag(&self.player_tag),
        })
    }

    /// Compact human-readable 3×3 summary for HUD/Contender views.
    pub fn summary(&self, catalog: &GridCatalog) -> String {
        let mut parts = Vec::new();
        for (idx, slot) in self.slots.iter().enumerate() {
            let Some(c) = slot else {
                continue;
            };
            let label = catalog
                .card(&c.card_id)
                .map_or(c.card_id.as_str(), |d| d.name.as_str());
            let prefix = if c.golden { "★" } else { "" };
            let ward = if c.warded { "[W]" } else { "" };
            parts.push(format!(
                "{}:{prefix}{label}{ward}",
                crate::grid_combat::slot_name(idx)
            ));
        }
        parts.join(" · ")
    }
}

/// Origin of a matched R1–R7 ghost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostSource {
    PlayerPool,
    SeededBot,
}

/// A blind same-round opponent ghost returned for Rounds 1–7 (strictly within `pool_version`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhostRecord {
    pub ghost_id: String,
    pub round: u32,
    pub pool_version: String,
    pub player_tag: String,
    pub board: GridBoardSnapshot,
    pub source: GhostSource,
}

/// Locked 24h Daily Champion snapshot (inspectable from Round 1, faced on Round 8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChampionRecord {
    pub day_key: String,
    pub pool_version: String,
    pub champion_id: String,
    pub player_tag: String,
    pub board: GridBoardSnapshot,
    pub crowned_at_unix: i64,
    pub is_seeded_default: bool,
    pub reign_record: String,
}

/// A live Contender who defeated Today's Champion on Round 8.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContenderRecord {
    pub contender_id: String,
    pub day_key: String,
    pub pool_version: String,
    pub rank: usize,
    pub player_tag: String,
    pub board: GridBoardSnapshot,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub matches_played: u32,
    /// Plain win-rate in basis points (`0..=10000`, e.g. `7500` = `75.00%`).
    pub win_rate_bps: u32,
    pub submitted_at_unix: i64,
}

/// Pinned run context captured at Round 1 start: pins `(pool_version, champion_id)` so rollover
/// applies only to new runs (`makscee/games#50` §5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedRunContext {
    pub run_id: String,
    pub day_key: String,
    pub pool_version: String,
    pub champion_id: String,
    pub champion: ChampionRecord,
}

// ---------------------------------------------------------------------------------------------
// HTTP JSON DTOs
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub day_key: String,
    pub pool_version: String,
    pub catalog_cards: usize,
    pub champion_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitGhostRequest {
    #[serde(default)]
    pub run_id: Option<String>,
    pub board: GridBoardSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitGhostResponse {
    pub ghost_id: String,
    pub round: u32,
    pub pool_version: String,
    pub card_count: usize,
    pub stored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchGhostResponse {
    pub ghost: GhostRecord,
    pub pool_size: usize,
    pub player_pool_size: usize,
    pub auto_seeded_bots_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChampionResponse {
    pub champion: ChampionRecord,
    pub champion_beaten_today: bool,
    pub contender_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrownSubmitRequest {
    pub day_key: String,
    pub pool_version: String,
    pub champion_id: String,
    #[serde(default)]
    pub run_id: Option<String>,
    pub board: GridBoardSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrownSubmitResponse {
    pub accepted: bool,
    pub battle_outcome: BattleOutcome,
    pub pairs_resolved: usize,
    pub player_hp_remaining: i32,
    pub champion_hp_remaining: i32,
    pub day_key: String,
    pub pool_version: String,
    pub champion_id: String,
    pub contender: Option<ContenderRecord>,
    pub champion_beaten_today: bool,
    /// Empty while Today's Champion has not yet been beaten today; otherwise Top 3 Contenders.
    pub top3: Vec<ContenderRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContendersResponse {
    pub day_key: String,
    pub pool_version: String,
    pub champion_id: String,
    pub champion_beaten_today: bool,
    pub total_contenders: usize,
    /// Strictly empty before Today's Champion has been beaten; exposes up to Top 3 once beaten.
    pub top3: Vec<ContenderRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoronationRequest {
    pub from_day_key: String,
    #[serde(default)]
    pub to_day_key: Option<String>,
    #[serde(default)]
    pub pool_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoronationResponse {
    pub from_day_key: String,
    pub to_day_key: String,
    pub pool_version: String,
    pub new_champion: ChampionRecord,
    pub contenders_evaluated: usize,
    pub carried_over_champion: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub error: String,
}

// ---------------------------------------------------------------------------------------------
// Pure-Rust UTC Day Key helpers (YYYY-MM-DD, Howard Hinnant civil calendar algorithm)
// ---------------------------------------------------------------------------------------------

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Converts a UTC Unix timestamp (seconds) into a canonical `"YYYY-MM-DD"` day key.
pub fn utc_day_key_from_unix(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Current UTC `"YYYY-MM-DD"` day key.
pub fn current_utc_day_key() -> String {
    utc_day_key_from_unix(now_unix_secs())
}

/// Validates and parses a `"YYYY-MM-DD"` UTC day key into `(year, month, day)`.
pub fn parse_utc_day_key(key: &str) -> Result<(i32, u32, u32), AsyncPvpError> {
    let bytes = key.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(AsyncPvpError::InvalidDayKey(key.to_string()));
    }
    let y: i32 = key[0..4]
        .parse()
        .map_err(|_| AsyncPvpError::InvalidDayKey(key.to_string()))?;
    let m: u32 = key[5..7]
        .parse()
        .map_err(|_| AsyncPvpError::InvalidDayKey(key.to_string()))?;
    let d: u32 = key[8..10]
        .parse()
        .map_err(|_| AsyncPvpError::InvalidDayKey(key.to_string()))?;
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return Err(AsyncPvpError::InvalidDayKey(key.to_string()));
    }
    Ok((y, m, d))
}

/// Returns the UTC day key `delta_days` away from `key` (e.g. `+1` for tomorrow, `-1` for yesterday).
pub fn shift_utc_day_key(key: &str, delta_days: i64) -> Result<String, AsyncPvpError> {
    let (y, m, d) = parse_utc_day_key(key)?;
    let days = days_from_civil(y, m, d) + delta_days;
    let (ny, nm, nd) = civil_from_days(days);
    Ok(format!("{ny:04}-{nm:02}-{nd:02}"))
}

pub fn next_utc_day_key(key: &str) -> Result<String, AsyncPvpError> {
    shift_utc_day_key(key, 1)
}

pub fn prev_utc_day_key(key: &str) -> Result<String, AsyncPvpError> {
    shift_utc_day_key(key, -1)
}

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let d = i64::from(d);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u32, d as u32)
}
