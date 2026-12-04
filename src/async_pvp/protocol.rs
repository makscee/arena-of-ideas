//! Shared Async PvP wire schema, board snapshot validation, and UTC day-key helpers.
//!
//! Pure Rust, zero Bevy dependencies — consumed directly by `arena_server`, `AsyncArenaClient`,
//! and Slice 6's Bevy tabletop integration.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::battle::{LANES, Outcome, StackedTeam};
use crate::run::{BoardSnapshot, CardCatalog, MAX_ROUNDS, RunError, SnapshotCard, tier_budget};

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
    UnknownCard(String),
    OverTierBudget {
        used: u32,
        limit: u32,
        round: u32,
    },
    BudgetMismatch {
        claimed: u32,
        actual: u32,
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
            AsyncPvpError::EmptyBoard => write!(f, "board snapshot must contain at least one card"),
            AsyncPvpError::UnknownCard(id) => write!(f, "unknown card '{id}'"),
            AsyncPvpError::OverTierBudget { used, limit, round } => {
                write!(
                    f,
                    "round {round} board uses {used}★, exceeding {limit}★ budget"
                )
            }
            AsyncPvpError::BudgetMismatch { claimed, actual } => {
                write!(
                    f,
                    "board tier_budget_sum ({claimed}★) does not match actual catalog sum ({actual}★)"
                )
            }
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

/// Serializable Async PvP board snapshot: 5-lane stacks (`bottom → top`), card IDs, Awoken flags,
/// round number, verified Tier Budget sum, and player tag/handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerBoardSnapshot {
    pub round: u32,
    /// Bottom → top stacks per lane.
    pub lanes: [Vec<SnapshotCard>; LANES],
    /// Sum of base Tier Budget costs (`★`) across all cards on the board.
    pub tier_budget_sum: u32,
    pub player_tag: String,
}

impl PlayerBoardSnapshot {
    /// Builds a validated [`PlayerBoardSnapshot`] from Slice 3's [`BoardSnapshot`].
    pub fn from_board_snapshot(
        snapshot: &BoardSnapshot,
        catalog: &CardCatalog,
        player_tag: impl Into<String>,
    ) -> Result<Self, AsyncPvpError> {
        let tier_budget_sum = snapshot.budget_used(catalog)?;
        let out = Self {
            round: snapshot.round,
            lanes: snapshot.lanes.clone(),
            tier_budget_sum,
            player_tag: normalize_player_tag(&player_tag.into()),
        };
        out.validate_for_range(catalog, 1, MAX_ROUNDS)?;
        Ok(out)
    }

    /// Converts back to Slice 3's [`BoardSnapshot`].
    pub fn to_board_snapshot(&self) -> BoardSnapshot {
        BoardSnapshot {
            round: self.round,
            lanes: self.lanes.clone(),
        }
    }

    /// Converts all 5 lane stacks into Slice 3's [`StackedTeam`] for deterministic simulation.
    pub fn to_stacked_team(&self, catalog: &CardCatalog) -> Result<StackedTeam, AsyncPvpError> {
        Ok(self.to_board_snapshot().to_stacked_team(catalog)?)
    }

    /// Total number of cards across all 5 lanes.
    pub fn card_count(&self) -> usize {
        self.lanes.iter().map(Vec::len).sum()
    }

    /// Validates card IDs, non-emptiness, round range, and Tier Budget compliance.
    /// Returns a normalized copy with canonical `player_tag` and verified `tier_budget_sum`.
    pub fn validate_for_range(
        &self,
        catalog: &CardCatalog,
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
        if self.card_count() == 0 {
            return Err(AsyncPvpError::EmptyBoard);
        }
        let actual = self.to_board_snapshot().budget_used(catalog)?;
        if self.tier_budget_sum != 0 && self.tier_budget_sum != actual {
            return Err(AsyncPvpError::BudgetMismatch {
                claimed: self.tier_budget_sum,
                actual,
            });
        }
        let limit = tier_budget(self.round);
        if actual > limit {
            return Err(AsyncPvpError::OverTierBudget {
                used: actual,
                limit,
                round: self.round,
            });
        }
        Ok(Self {
            round: self.round,
            lanes: self.lanes.clone(),
            tier_budget_sum: actual,
            player_tag: normalize_player_tag(&self.player_tag),
        })
    }

    /// Compact human-readable lane summary for HUD/Contender views.
    pub fn summary(&self, catalog: &CardCatalog) -> String {
        let mut parts = Vec::new();
        for (lane_idx, stack) in self.lanes.iter().enumerate() {
            if stack.is_empty() {
                continue;
            }
            let cards: Vec<String> = stack
                .iter()
                .map(|c| {
                    let label = catalog
                        .card(&c.card_id)
                        .map_or(c.card_id.as_str(), |def| def.name.as_str());
                    if c.awoken {
                        format!("★{label}")
                    } else {
                        label.to_string()
                    }
                })
                .collect();
            parts.push(format!("L{}: {}", lane_idx + 1, cards.join("/")));
        }
        parts.join(" · ")
    }
}

/// Origin of a matched R1–R11 ghost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostSource {
    PlayerPool,
    SeededFallback,
}

/// A blind same-round opponent ghost returned for Rounds 1–11.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhostRecord {
    pub ghost_id: String,
    pub round: u32,
    pub player_tag: String,
    pub board: PlayerBoardSnapshot,
    pub source: GhostSource,
}

/// Locked 24h Daily Champion snapshot (inspectable from Round 1, faced on Round 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChampionRecord {
    pub day_key: String,
    pub champion_id: String,
    pub player_tag: String,
    pub board: PlayerBoardSnapshot,
    pub crowned_at_unix: i64,
    pub is_seeded_default: bool,
    pub reign_record: String,
}

/// A live Contender who defeated Today's Champion on Round 12.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContenderRecord {
    pub contender_id: String,
    pub day_key: String,
    pub rank: usize,
    pub player_tag: String,
    pub board: PlayerBoardSnapshot,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub matches_played: u32,
    /// Plain win-rate in basis points (`0..=10000`, e.g. `7500` = `75.00%`).
    pub win_rate_bps: u32,
    pub submitted_at_unix: i64,
}

/// Pinned run context captured on Round 1 so a run never switches Champion mid-run across midnight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedRunContext {
    pub run_id: String,
    pub day_key: String,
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
    pub catalog_cards: usize,
    pub champion_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitGhostRequest {
    #[serde(default)]
    pub run_id: Option<String>,
    pub board: PlayerBoardSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitGhostResponse {
    pub ghost_id: String,
    pub round: u32,
    pub tier_budget_sum: u32,
    pub stored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchGhostResponse {
    pub ghost: GhostRecord,
    pub pool_size: usize,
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
    pub champion_id: String,
    #[serde(default)]
    pub run_id: Option<String>,
    pub board: PlayerBoardSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrownSubmitResponse {
    pub accepted: bool,
    pub battle_outcome: Outcome,
    pub battle_rounds: u32,
    pub player_hp_remaining: i32,
    pub champion_hp_remaining: i32,
    pub day_key: String,
    pub champion_id: String,
    pub contender: Option<ContenderRecord>,
    pub champion_beaten_today: bool,
    /// Empty while Today's Champion has not yet been beaten today; otherwise Top 3 Contenders.
    pub top3: Vec<ContenderRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContendersResponse {
    pub day_key: String,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoronationResponse {
    pub from_day_key: String,
    pub to_day_key: String,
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
    let yoe = y - era * 400; // [0, 399]
    let m = i64::from(m);
    let d = i64::from(d);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u32, d as u32)
}
