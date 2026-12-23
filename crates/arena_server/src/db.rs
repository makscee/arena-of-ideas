//! SQLite store for Arena of Ideas online mode (accounts, sessions, Telegram
//! deep-link auth, shared 10-floor seeded Tower, persistent Runs, Battles,
//! and Recent Tower Activity).
use arena_core::{
    duel::Unit,
    run::{Fight, ResultKind, Run, Tower},
    shop::{PLAYTEST, ShopAction},
    tier_one::simulate,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{RngCore, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;
pub const TELEGRAM_CODE_TTL_SECS: i64 = 10 * 60;
const MAX_CHALLENGERS_PER_FLOOR: i64 = 40;
const BOT_NAMES: [&str; 8] = [
    "bot-vanguard",
    "bot-martyr",
    "bot-swarm",
    "bot-hexer",
    "bot-affliction",
    "bot-catalyst",
    "bot-hyperfuse",
    "bot-tempopivot",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub id: String,
    pub username: String,
    pub is_bot: bool,
    pub telegram_linked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tg_username: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrownInfo {
    pub floor: u32,
    pub owner_name: String,
    pub is_bot: bool,
    pub defenses: u32,
    pub claimed_at: Option<i64>,
    pub team: Vec<Unit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityItem {
    pub id: i64,
    pub kind: String,
    pub floor: u32,
    pub winner_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loser_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battle_id: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerSummary {
    pub height: u32,
    pub crown: CrownInfo,
    pub activity: Vec<ActivityItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleRecord {
    pub id: String,
    pub floor: u32,
    pub fight_kind: Fight,
    pub left_name: String,
    pub right_name: String,
    pub left_team: Vec<Unit>,
    pub right_team: Vec<Unit>,
    pub seed: u32,
    pub outcome: ResultKind,
    pub turns: u32,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastFightInfo {
    pub kind: Fight,
    pub outcome: ResultKind,
    pub floor: u32,
    pub battle_id: String,
    pub opponent_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSnapshot {
    pub id: String,
    pub revision: u64,
    pub over: bool,
    pub run: Run,
    pub tower_height: u32,
    pub has_boss: bool,
    pub pending_battle: Option<BattleRecord>,
    pub last_fight: Option<LastFightInfo>,
}

#[derive(Clone, Debug)]
pub struct TelegramCodeRow {
    pub code_hash: String,
    pub poll_secret_hash: String,
    pub player_id: Option<String>,
    pub asked_tg_id: Option<String>,
    pub asked_kind: Option<String>,
    pub asked_player_id: Option<String>,
    pub ready_player_id: Option<String>,
    pub declined: bool,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(Debug)]
pub enum DbError {
    BadRequest(String),
    Unauthorized(String),
    Conflict(String),
    NotFound(String),
    Internal(String),
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadRequest(s)
            | Self::Unauthorized(s)
            | Self::Conflict(s)
            | Self::NotFound(s)
            | Self::Internal(s) => f.write_str(s),
        }
    }
}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Internal(format!("sqlite error: {e}"))
    }
}

impl From<serde_json::Error> for DbError {
    fn from(e: serde_json::Error) -> Self {
        Self::Internal(format!("json error: {e}"))
    }
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn hash_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn random_token(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn random_short_id(len: usize) -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut buf = vec![0u8; len];
    OsRng.fill_bytes(&mut buf);
    buf.into_iter()
        .map(|b| ALPHABET[(b as usize) % ALPHABET.len()] as char)
        .collect()
}

pub fn normalize_username(raw: &str) -> Result<String, DbError> {
    let collapsed: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let count = collapsed.chars().count();
    if !(2..=20).contains(&count) {
        return Err(DbError::BadRequest(
            "Username must be 2–20 characters.".into(),
        ));
    }
    let mut chars = collapsed.chars();
    let first = chars.next().unwrap();
    if !first.is_alphanumeric() {
        return Err(DbError::BadRequest(
            "Username must start with a letter or number.".into(),
        ));
    }
    if !collapsed
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
    {
        return Err(DbError::BadRequest(
            "Use letters, numbers, spaces, _ or - only.".into(),
        ));
    }
    let lower = collapsed.to_lowercase();
    if lower.starts_with("bot-")
        || lower == "bot"
        || lower == "ghost"
        || lower == "ghosts"
        || lower == "admin"
        || lower == "system"
    {
        return Err(DbError::BadRequest("That username is reserved.".into()));
    }
    Ok(collapsed)
}

pub fn sanitize_telegram_name(first_name: &str, last_name: Option<&str>, username: Option<&str>) -> String {
    let clean = |s: &str| -> String {
        let filtered: String = s
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
            .collect();
        let collapsed: String = filtered
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let trimmed: String = collapsed.chars().take(20).collect();
        trimmed.trim().to_owned()
    };
    let combined = match last_name {
        Some(l) if !l.trim().is_empty() => format!("{first_name} {l}"),
        _ => first_name.to_owned(),
    };
    let mut candidate = clean(&combined);
    if candidate.chars().count() < 2
        && let Some(u) = username
    {
        candidate = clean(u);
    }
    if candidate.chars().count() < 2
        || !candidate.chars().next().is_some_and(char::is_alphanumeric)
    {
        candidate = "Player".into();
    }
    let lower = candidate.to_lowercase();
    if lower.starts_with("bot-") || matches!(lower.as_str(), "bot" | "ghost" | "ghosts" | "admin" | "system") {
        candidate = format!("Tg {candidate}").chars().take(20).collect::<String>().trim().to_owned();
    }
    candidate
}

pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| DbError::Internal(format!("create db dir: {e}")))?;
        }
        let conn = Connection::open(path)?;
        let mut db = Self { conn };
        db.init()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let mut db = Self { conn };
        db.init()?;
        Ok(db)
    }

    fn init(&mut self) -> Result<(), DbError> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;

             CREATE TABLE IF NOT EXISTS players (
               id TEXT PRIMARY KEY,
               username TEXT NOT NULL,
               username_lower TEXT NOT NULL UNIQUE,
               is_bot INTEGER NOT NULL DEFAULT 0,
               tg_user_id TEXT UNIQUE,
               tg_username TEXT,
               created_at INTEGER NOT NULL,
               updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS sessions (
               token_hash TEXT PRIMARY KEY,
               player_id TEXT NOT NULL REFERENCES players(id) ON DELETE CASCADE,
               created_at INTEGER NOT NULL,
               last_seen_at INTEGER NOT NULL,
               expires_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_sessions_player ON sessions(player_id);

             CREATE TABLE IF NOT EXISTS telegram_codes (
               code_hash TEXT PRIMARY KEY,
               poll_secret_hash TEXT NOT NULL,
               player_id TEXT REFERENCES players(id) ON DELETE CASCADE,
               asked_tg_id TEXT,
               asked_kind TEXT,
               asked_player_id TEXT,
               ready_player_id TEXT REFERENCES players(id) ON DELETE CASCADE,
               declined INTEGER NOT NULL DEFAULT 0,
               created_at INTEGER NOT NULL,
               expires_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS tower_floors (
               floor INTEGER PRIMARY KEY,
               boss_team_json TEXT,
               boss_player_id TEXT REFERENCES players(id),
               boss_username TEXT,
               boss_is_bot INTEGER NOT NULL DEFAULT 0,
               boss_claimed_at INTEGER,
               boss_defenses INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS tower_challengers (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               floor INTEGER NOT NULL,
               player_id TEXT REFERENCES players(id),
               username TEXT NOT NULL,
               is_bot INTEGER NOT NULL DEFAULT 0,
               team_json TEXT NOT NULL,
               created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_challengers_floor ON tower_challengers(floor, id DESC);

             CREATE TABLE IF NOT EXISTS battles (
               id TEXT PRIMARY KEY,
               floor INTEGER NOT NULL,
               fight_kind TEXT NOT NULL,
               left_player_id TEXT REFERENCES players(id),
               left_name TEXT NOT NULL,
               right_player_id TEXT REFERENCES players(id),
               right_name TEXT NOT NULL,
               left_team_json TEXT NOT NULL,
               right_team_json TEXT NOT NULL,
               seed INTEGER NOT NULL,
               outcome TEXT NOT NULL,
               turns INTEGER NOT NULL,
               created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS tower_activity (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               kind TEXT NOT NULL,
               floor INTEGER NOT NULL,
               winner_id TEXT REFERENCES players(id),
               winner_name TEXT NOT NULL,
               loser_name TEXT,
               battle_id TEXT REFERENCES battles(id),
               created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS runs (
               id TEXT PRIMARY KEY,
               player_id TEXT NOT NULL REFERENCES players(id) ON DELETE CASCADE,
               status TEXT NOT NULL,
               revision INTEGER NOT NULL DEFAULT 1,
               state_json TEXT NOT NULL,
               pending_battle_id TEXT REFERENCES battles(id),
               last_fight_json TEXT,
               created_at INTEGER NOT NULL,
               updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_runs_player_status ON runs(player_id, status, updated_at DESC);",
        )?;
        self.seed_tower_if_empty()?;
        self.init_chains()?;
        Ok(())
    }

    fn seed_tower_if_empty(&mut self) -> Result<(), DbError> {
        let count: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM tower_floors", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }
        let now = now_unix();
        let seeded = Tower::seeded_10();
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut bot_ids = Vec::with_capacity(BOT_NAMES.len());
        for (i, name) in BOT_NAMES.iter().enumerate() {
            let id = format!("bot_{i}");
            tx.execute(
                "INSERT OR IGNORE INTO players (id, username, username_lower, is_bot, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 1, ?4, ?4)",
                params![id, name, name.to_lowercase(), now],
            )?;
            bot_ids.push((id, (*name).to_owned()));
        }

        let initial_len = seeded.initial_len() as usize;
        for (idx, floor) in seeded.floors().iter().enumerate() {
            let floor_num = (idx + 1) as u32;
            if idx < initial_len {
                tx.execute(
                    "INSERT INTO tower_floors (floor, boss_team_json, boss_player_id, boss_username, boss_is_bot, boss_claimed_at, boss_defenses)
                     VALUES (?1, NULL, NULL, NULL, 1, NULL, 0)",
                    params![floor_num],
                )?;
                continue;
            }
            let (ref boss_id, ref boss_name) = bot_ids[(idx * 3 + 1) % bot_ids.len()];
            let boss_json = floor
                .boss
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            tx.execute(
                "INSERT INTO tower_floors (floor, boss_team_json, boss_player_id, boss_username, boss_is_bot, boss_claimed_at, boss_defenses)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5, 0)",
                params![floor_num, boss_json, boss_id, boss_name, now],
            )?;
            for (c_idx, team) in floor.challengers.iter().enumerate() {
                let (ref c_id, ref c_name) = bot_ids[(idx + c_idx) % bot_ids.len()];
                let team_json = serde_json::to_string(team)?;
                tx.execute(
                    "INSERT INTO tower_challengers (floor, player_id, username, is_bot, team_json, created_at)
                     VALUES (?1, ?2, ?3, 1, ?4, ?5)",
                    params![floor_num, c_id, c_name, team_json, now],
                )?;
            }
        }

        let top_floor = seeded.height();
        let (ref champ_id, ref champ_name) =
            bot_ids[((top_floor as usize - 1) * 3 + 1) % bot_ids.len()];
        tx.execute(
            "INSERT INTO tower_activity (kind, floor, winner_id, winner_name, loser_name, battle_id, created_at)
             VALUES ('champion', ?1, ?2, ?3, NULL, NULL, ?4)",
            params![top_floor, champ_id, champ_name, now],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_player(&self, id: &str) -> Result<Option<PlayerInfo>, DbError> {
        self.conn
            .query_row(
                "SELECT id, username, is_bot, tg_user_id, tg_username FROM players WHERE id = ?1",
                params![id],
                |r| {
                    let tg_id: Option<String> = r.get(3)?;
                    Ok(PlayerInfo {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        is_bot: r.get::<_, i64>(2)? != 0,
                        telegram_linked: tg_id.is_some(),
                        tg_username: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(DbError::from)
    }

    pub fn get_player_by_tg_id(&self, tg_user_id: &str) -> Result<Option<PlayerInfo>, DbError> {
        self.conn
            .query_row(
                "SELECT id, username, is_bot, tg_user_id, tg_username FROM players WHERE tg_user_id = ?1",
                params![tg_user_id],
                |r| {
                    let tg_id: Option<String> = r.get(3)?;
                    Ok(PlayerInfo {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        is_bot: r.get::<_, i64>(2)? != 0,
                        telegram_linked: tg_id.is_some(),
                        tg_username: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(DbError::from)
    }

    pub fn username_taken(&self, username: &str, exclude_player_id: Option<&str>) -> Result<bool, DbError> {
        let lower = username.to_lowercase();
        let existing: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM players WHERE username_lower = ?1",
                params![lower],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match (existing, exclude_player_id) {
            (Some(id), Some(excl)) => id != excl,
            (Some(_), None) => true,
            (None, _) => false,
        })
    }

    pub fn find_free_username(&self, base: &str) -> Result<String, DbError> {
        let clean = normalize_username(base).unwrap_or_else(|_| "Player".into());
        if !self.username_taken(&clean, None)? {
            return Ok(clean);
        }
        for n in 2..1000 {
            let suffix = format!(" {n}");
            let max_prefix = 20usize.saturating_sub(suffix.len());
            let prefix: String = clean.chars().take(max_prefix).collect();
            let candidate = format!("{}{suffix}", prefix.trim_end());
            if normalize_username(&candidate).is_ok() && !self.username_taken(&candidate, None)? {
                return Ok(candidate);
            }
        }
        Ok(format!("Player {}", random_short_id(4)))
    }

    pub fn create_guest_and_session(
        &mut self,
        raw_username: &str,
        now: i64,
    ) -> Result<(PlayerInfo, String), DbError> {
        let username = normalize_username(raw_username)?;
        let lower = username.to_lowercase();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM players WHERE username_lower = ?1",
                params![lower],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_some() {
            return Err(DbError::Conflict("That username is already taken.".into()));
        }
        let player_id = format!("p_{}", random_token(12));
        tx.execute(
            "INSERT INTO players (id, username, username_lower, is_bot, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?4)",
            params![player_id, username, lower, now],
        )?;
        let token = random_token(32);
        let token_hash = hash_token(&token);
        tx.execute(
            "INSERT INTO sessions (token_hash, player_id, created_at, last_seen_at, expires_at)
             VALUES (?1, ?2, ?3, ?3, ?4)",
            params![token_hash, player_id, now, now + SESSION_TTL_SECS],
        )?;
        tx.commit()?;
        Ok((
            PlayerInfo {
                id: player_id,
                username,
                is_bot: false,
                telegram_linked: false,
                tg_username: None,
            },
            token,
        ))
    }

    pub fn rename_player(
        &mut self,
        player_id: &str,
        raw_username: &str,
        now: i64,
    ) -> Result<PlayerInfo, DbError> {
        let username = normalize_username(raw_username)?;
        let lower = username.to_lowercase();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let clash: Option<String> = tx
            .query_row(
                "SELECT id FROM players WHERE username_lower = ?1 AND id != ?2",
                params![lower, player_id],
                |r| r.get(0),
            )
            .optional()?;
        if clash.is_some() {
            return Err(DbError::Conflict("That username is already taken.".into()));
        }
        let changed = tx.execute(
            "UPDATE players SET username = ?1, username_lower = ?2, updated_at = ?3 WHERE id = ?4",
            params![username, lower, now, player_id],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound("Player not found.".into()));
        }
        // Keep floor boss / challenger display labels in sync with renamed player.
        tx.execute(
            "UPDATE tower_floors SET boss_username = ?1 WHERE boss_player_id = ?2",
            params![username, player_id],
        )?;
        tx.execute(
            "UPDATE tower_challengers SET username = ?1 WHERE player_id = ?2",
            params![username, player_id],
        )?;
        tx.commit()?;
        self.get_player(player_id)?
            .ok_or_else(|| DbError::NotFound("Player not found.".into()))
    }

    pub fn create_session(&mut self, player_id: &str, now: i64) -> Result<String, DbError> {
        let token = random_token(32);
        let token_hash = hash_token(&token);
        self.conn.execute(
            "INSERT INTO sessions (token_hash, player_id, created_at, last_seen_at, expires_at)
             VALUES (?1, ?2, ?3, ?3, ?4)",
            params![token_hash, player_id, now, now + SESSION_TTL_SECS],
        )?;
        Ok(token)
    }

    pub fn resolve_session(&mut self, raw_token: &str, now: i64) -> Result<Option<PlayerInfo>, DbError> {
        if raw_token.is_empty() {
            return Ok(None);
        }
        let token_hash = hash_token(raw_token);
        let row: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT player_id, expires_at FROM sessions WHERE token_hash = ?1",
                params![token_hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((player_id, expires_at)) = row else {
            return Ok(None);
        };
        if expires_at <= now {
            let _ = self
                .conn
                .execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash]);
            return Ok(None);
        }
        let _ = self.conn.execute(
            "UPDATE sessions SET last_seen_at = ?1 WHERE token_hash = ?2",
            params![now, token_hash],
        );
        self.get_player(&player_id)
    }

    pub fn delete_session(&mut self, raw_token: &str) -> Result<(), DbError> {
        if raw_token.is_empty() {
            return Ok(());
        }
        let token_hash = hash_token(raw_token);
        self.conn
            .execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash])?;
        Ok(())
    }

    // --- Telegram deep-link auth ---

    pub fn create_telegram_code(
        &mut self,
        player_id: Option<&str>,
        now: i64,
    ) -> Result<(String, String, i64), DbError> {
        if let Some(pid) = player_id {
            let player = self
                .get_player(pid)?
                .ok_or_else(|| DbError::NotFound("Player not found.".into()))?;
            if player.is_bot {
                return Err(DbError::BadRequest("Bots cannot link Telegram.".into()));
            }
            if player.telegram_linked {
                return Err(DbError::Conflict(
                    "Telegram is already linked to this account.".into(),
                ));
            }
        }
        let _ = self
            .conn
            .execute("DELETE FROM telegram_codes WHERE expires_at <= ?1", params![now]);
        let code = random_token(18);
        let poll_secret = random_token(24);
        let code_hash = hash_token(&code);
        let poll_secret_hash = hash_token(&poll_secret);
        let expires_at = now + TELEGRAM_CODE_TTL_SECS;
        self.conn.execute(
            "INSERT INTO telegram_codes (code_hash, poll_secret_hash, player_id, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![code_hash, poll_secret_hash, player_id, now, expires_at],
        )?;
        Ok((code, poll_secret, expires_at))
    }

    pub fn get_telegram_code(&self, code: &str) -> Result<Option<TelegramCodeRow>, DbError> {
        let code_hash = hash_token(code);
        self.conn
            .query_row(
                "SELECT code_hash, poll_secret_hash, player_id, asked_tg_id, asked_kind, asked_player_id,
                        ready_player_id, declined, created_at, expires_at
                 FROM telegram_codes WHERE code_hash = ?1",
                params![code_hash],
                |r| {
                    Ok(TelegramCodeRow {
                        code_hash: r.get(0)?,
                        poll_secret_hash: r.get(1)?,
                        player_id: r.get(2)?,
                        asked_tg_id: r.get(3)?,
                        asked_kind: r.get(4)?,
                        asked_player_id: r.get(5)?,
                        ready_player_id: r.get(6)?,
                        declined: r.get::<_, i64>(7)? != 0,
                        created_at: r.get(8)?,
                        expires_at: r.get(9)?,
                    })
                },
            )
            .optional()
            .map_err(DbError::from)
    }

    pub fn mark_telegram_asked(
        &mut self,
        code_hash: &str,
        tg_user_id: &str,
        kind: &str,
        target_player_id: Option<&str>,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE telegram_codes
             SET asked_tg_id = ?1, asked_kind = ?2, asked_player_id = ?3
             WHERE code_hash = ?4",
            params![tg_user_id, kind, target_player_id, code_hash],
        )?;
        Ok(())
    }

    pub fn mark_telegram_declined(&mut self, code_hash: &str) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE telegram_codes SET declined = 1 WHERE code_hash = ?1",
            params![code_hash],
        )?;
        Ok(())
    }

    pub fn drop_telegram_code(&mut self, code_hash: &str) -> Result<bool, DbError> {
        let n = self.conn.execute(
            "DELETE FROM telegram_codes WHERE code_hash = ?1",
            params![code_hash],
        )?;
        Ok(n > 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finalize_telegram_yes(
        &mut self,
        code_hash: &str,
        kind: &str,
        target_player_id: Option<&str>,
        tg_user_id: &str,
        tg_username: Option<&str>,
        suggested_name: &str,
        now: i64,
    ) -> Result<String, DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let final_player_id = match kind {
            "login" => {
                let pid = target_player_id
                    .ok_or_else(|| DbError::BadRequest("Missing login target.".into()))?
                    .to_owned();
                tx.execute(
                    "UPDATE players SET tg_username = ?1, updated_at = ?2 WHERE id = ?3",
                    params![tg_username, now, pid],
                )?;
                pid
            }
            "link" => {
                let pid = target_player_id
                    .ok_or_else(|| DbError::BadRequest("Missing link target.".into()))?
                    .to_owned();
                let changed = tx.execute(
                    "UPDATE players SET tg_user_id = ?1, tg_username = ?2, updated_at = ?3
                     WHERE id = ?4 AND tg_user_id IS NULL",
                    params![tg_user_id, tg_username, now, pid],
                )?;
                if changed == 0 {
                    return Err(DbError::Conflict("Account already linked.".into()));
                }
                pid
            }
            "new" => {
                let base = normalize_username(suggested_name).unwrap_or_else(|_| "Player".into());
                let mut chosen = base.clone();
                let mut taken: Option<String> = tx
                    .query_row(
                        "SELECT id FROM players WHERE username_lower = ?1",
                        params![chosen.to_lowercase()],
                        |r| r.get(0),
                    )
                    .optional()?;
                if taken.is_some() {
                    for n in 2..1000 {
                        let suffix = format!(" {n}");
                        let max_prefix = 20usize.saturating_sub(suffix.len());
                        let prefix: String = base.chars().take(max_prefix).collect();
                        let cand = format!("{}{suffix}", prefix.trim_end());
                        taken = tx
                            .query_row(
                                "SELECT id FROM players WHERE username_lower = ?1",
                                params![cand.to_lowercase()],
                                |r| r.get(0),
                            )
                            .optional()?;
                        if taken.is_none() {
                            chosen = cand;
                            break;
                        }
                    }
                    if taken.is_some() {
                        chosen = format!("Player {}", random_short_id(4));
                    }
                }
                let pid = format!("p_{}", random_token(12));
                tx.execute(
                    "INSERT INTO players (id, username, username_lower, is_bot, tg_user_id, tg_username, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?6)",
                    params![pid, chosen, chosen.to_lowercase(), tg_user_id, tg_username, now],
                )?;
                pid
            }
            _ => return Err(DbError::BadRequest("Invalid Telegram auth kind.".into())),
        };
        tx.execute(
            "UPDATE telegram_codes SET ready_player_id = ?1 WHERE code_hash = ?2",
            params![final_player_id, code_hash],
        )?;
        tx.commit()?;
        Ok(final_player_id)
    }

    pub fn cancel_telegram_code(
        &mut self,
        code: &str,
        poll_secret: &str,
        current_player_id: Option<&str>,
    ) -> Result<bool, DbError> {
        if code.is_empty() || poll_secret.is_empty() {
            return Ok(false);
        }
        let code_hash = hash_token(code);
        let secret_hash = hash_token(poll_secret);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT poll_secret_hash, player_id FROM telegram_codes WHERE code_hash = ?1",
                params![code_hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((stored_secret_hash, owner_player_id)) = row else {
            return Ok(false);
        };
        if stored_secret_hash != secret_hash {
            return Err(DbError::Unauthorized("Invalid Telegram poll secret.".into()));
        }
        if let Some(ref owner) = owner_player_id
            && current_player_id != Some(owner.as_str())
        {
            return Err(DbError::Unauthorized(
                "Telegram link challenge belongs to a different session.".into(),
            ));
        }
        let deleted = tx.execute(
            "DELETE FROM telegram_codes WHERE code_hash = ?1",
            params![code_hash],
        )?;
        tx.commit()?;
        Ok(deleted > 0)
    }

    pub fn poll_telegram_code(
        &mut self,
        code: &str,
        poll_secret: &str,
        current_player_id: Option<&str>,
        now: i64,
    ) -> Result<TelegramPollState, DbError> {
        if code.is_empty() || poll_secret.is_empty() {
            return Ok(TelegramPollState::Expired);
        }
        let code_hash = hash_token(code);
        let secret_hash = hash_token(poll_secret);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        struct PollRow {
            poll_secret_hash: String,
            owner_player_id: Option<String>,
            ready_player_id: Option<String>,
            declined: i64,
            expires_at: i64,
        }
        let row = tx
            .query_row(
                "SELECT poll_secret_hash, player_id, ready_player_id, declined, expires_at
                 FROM telegram_codes WHERE code_hash = ?1",
                params![code_hash],
                |r| {
                    Ok(PollRow {
                        poll_secret_hash: r.get(0)?,
                        owner_player_id: r.get(1)?,
                        ready_player_id: r.get(2)?,
                        declined: r.get(3)?,
                        expires_at: r.get(4)?,
                    })
                },
            )
            .optional()?;
        let Some(row) = row else {
            return Ok(TelegramPollState::Expired);
        };
        // Reject callers that do not hold the browser-only secret or the initiating guest session.
        if row.poll_secret_hash != secret_hash {
            return Err(DbError::Unauthorized("Invalid Telegram poll secret.".into()));
        }
        if let Some(ref owner) = row.owner_player_id
            && current_player_id != Some(owner.as_str())
        {
            return Err(DbError::Unauthorized(
                "Telegram link must be completed from the initiating browser session.".into(),
            ));
        }
        if row.expires_at <= now {
            tx.execute(
                "DELETE FROM telegram_codes WHERE code_hash = ?1",
                params![code_hash],
            )?;
            tx.commit()?;
            return Ok(TelegramPollState::Expired);
        }
        if row.declined != 0 {
            tx.execute(
                "DELETE FROM telegram_codes WHERE code_hash = ?1",
                params![code_hash],
            )?;
            tx.commit()?;
            return Ok(TelegramPollState::Declined);
        }
        let Some(player_id) = row.ready_player_id else {
            return Ok(TelegramPollState::Waiting);
        };
        // Single-use: delete the code inside the immediate transaction before minting a session.
        let deleted = tx.execute(
            "DELETE FROM telegram_codes WHERE code_hash = ?1",
            params![code_hash],
        )?;
        if deleted == 0 {
            return Ok(TelegramPollState::Expired);
        }
        let token = random_token(32);
        let token_hash = hash_token(&token);
        tx.execute(
            "INSERT INTO sessions (token_hash, player_id, created_at, last_seen_at, expires_at)
             VALUES (?1, ?2, ?3, ?3, ?4)",
            params![token_hash, player_id, now, now + SESSION_TTL_SECS],
        )?;
        tx.commit()?;
        let Some(player) = self.get_player(&player_id)? else {
            return Ok(TelegramPollState::Expired);
        };
        Ok(TelegramPollState::Ready(player, token))
    }

    // --- Tower queries ---

    pub fn tower_height(&self) -> Result<u32, DbError> {
        let h: u32 = self
            .conn
            .query_row("SELECT COALESCE(MAX(floor), 3) FROM tower_floors", [], |r| {
                r.get(0)
            })?;
        Ok(h.max(3))
    }

    pub fn floor_has_boss(&self, floor: u32) -> Result<bool, DbError> {
        let has: Option<bool> = self
            .conn
            .query_row(
                "SELECT boss_team_json IS NOT NULL FROM tower_floors WHERE floor = ?1",
                params![floor],
                |r| Ok(r.get::<_, i64>(0)? != 0),
            )
            .optional()?;
        Ok(has.unwrap_or(false))
    }

    pub fn tower_summary(&self) -> Result<TowerSummary, DbError> {
        let height = self.tower_height()?;
        struct CrownRow {
            team_json: Option<String>,
            owner: Option<String>,
            is_bot: i64,
            claimed_at: Option<i64>,
            defenses: u32,
        }
        let row = self
            .conn
            .query_row(
                "SELECT boss_team_json, boss_username, boss_is_bot, boss_claimed_at, boss_defenses
                 FROM tower_floors WHERE floor = ?1",
                params![height],
                |r| {
                    Ok(CrownRow {
                        team_json: r.get(0)?,
                        owner: r.get(1)?,
                        is_bot: r.get(2)?,
                        claimed_at: r.get(3)?,
                        defenses: r.get(4)?,
                    })
                },
            )
            .optional()?;

        let crown = match row {
            Some(CrownRow {
                team_json: Some(team_json),
                owner,
                is_bot,
                claimed_at,
                defenses,
            }) => {
                let team = decode_units_with_stats(&team_json)?;
                CrownInfo {
                    floor: height,
                    owner_name: owner.unwrap_or_else(|| "Unknown".into()),
                    is_bot: is_bot != 0,
                    defenses,
                    claimed_at,
                    team,
                }
            }
            _ => {
                let fallback = Tower::default();
                CrownInfo {
                    floor: height,
                    owner_name: "Ghosts".into(),
                    is_bot: true,
                    defenses: 0,
                    claimed_at: None,
                    team: fallback.crown().to_vec(),
                }
            }
        };

        let mut stmt = self.conn.prepare(
            "SELECT id, kind, floor, winner_name, loser_name, battle_id, created_at
             FROM tower_activity
             ORDER BY id DESC
             LIMIT 20",
        )?;
        let activity = stmt
            .query_map([], |r| {
                Ok(ActivityItem {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    floor: r.get(2)?,
                    winner_name: r.get(3)?,
                    loser_name: r.get(4)?,
                    battle_id: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(TowerSummary {
            height,
            crown,
            activity,
        })
    }

    // --- Runs & Battles ---

    pub fn get_battle(&self, id: &str) -> Result<Option<BattleRecord>, DbError> {
        struct RawBattle {
            id: String,
            floor: u32,
            fight_kind: String,
            left_name: String,
            right_name: String,
            left_json: String,
            right_json: String,
            seed: u32,
            outcome: String,
            turns: u32,
            created_at: i64,
        }
        let row = self
            .conn
            .query_row(
                "SELECT id, floor, fight_kind, left_name, right_name, left_team_json, right_team_json,
                        seed, outcome, turns, created_at
                 FROM battles WHERE id = ?1",
                params![id],
                |r| {
                    Ok(RawBattle {
                        id: r.get(0)?,
                        floor: r.get(1)?,
                        fight_kind: r.get(2)?,
                        left_name: r.get(3)?,
                        right_name: r.get(4)?,
                        left_json: r.get(5)?,
                        right_json: r.get(6)?,
                        seed: r.get(7)?,
                        outcome: r.get(8)?,
                        turns: r.get(9)?,
                        created_at: r.get(10)?,
                    })
                },
            )
            .optional()?;
        let Some(raw) = row else {
            return Ok(None);
        };
        Ok(Some(BattleRecord {
            id: raw.id,
            floor: raw.floor,
            fight_kind: parse_fight(&raw.fight_kind)?,
            left_name: raw.left_name,
            right_name: raw.right_name,
            left_team: decode_units_with_stats(&raw.left_json)?,
            right_team: decode_units_with_stats(&raw.right_json)?,
            seed: raw.seed,
            outcome: parse_result(&raw.outcome)?,
            turns: raw.turns,
            created_at: raw.created_at,
        }))
    }

    pub fn get_active_run(&self, player_id: &str) -> Result<Option<RunSnapshot>, DbError> {
        struct RunRow {
            id: String,
            revision: u64,
            state_json: String,
            pending_battle_id: Option<String>,
            last_fight_json: Option<String>,
        }
        let row = self
            .conn
            .query_row(
                "SELECT id, revision, state_json, pending_battle_id, last_fight_json
                 FROM runs
                 WHERE player_id = ?1 AND status = 'active'
                 ORDER BY updated_at DESC
                 LIMIT 1",
                params![player_id],
                |r| {
                    Ok(RunRow {
                        id: r.get(0)?,
                        revision: r.get(1)?,
                        state_json: r.get(2)?,
                        pending_battle_id: r.get(3)?,
                        last_fight_json: r.get(4)?,
                    })
                },
            )
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        let run: Run = serde_json::from_str(&row.state_json)?;
        let over = run.over();
        let tower_height = self.tower_height()?;
        let has_boss = self.floor_has_boss(run.shop.floor)?;
        let pending_battle = match row.pending_battle_id {
            Some(bid) => self.get_battle(&bid)?,
            None => None,
        };
        let last_fight = row
            .last_fight_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?;
        Ok(Some(RunSnapshot {
            id: row.id,
            revision: row.revision,
            over,
            run: run.redacted_for_client(),
            tower_height,
            has_boss,
            pending_battle,
            last_fight,
        }))
    }

    pub fn start_or_resume_run(
        &mut self,
        player_id: &str,
        force_new: bool,
        expected_run_id: Option<&str>,
        expected_revision: Option<u64>,
        now: i64,
    ) -> Result<RunSnapshot, DbError> {
        if !force_new
            && let Some(existing) = self.get_active_run(player_id)?
            && !existing.over
        {
            return Ok(existing);
        }
        let seed = OsRng.next_u64().max(1);
        let run = Run::new(seed, PLAYTEST);
        let run_id = format!("r_{}", random_short_id(10));
        let state_json = serde_json::to_string(&run)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if force_new
            && let Some((cur_id, cur_rev)) = tx
                .query_row(
                    "SELECT id, revision FROM runs
                     WHERE player_id = ?1 AND status = 'active'
                     ORDER BY updated_at DESC LIMIT 1",
                    params![player_id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?)),
                )
                .optional()?
        {
            match (expected_run_id, expected_revision) {
                (Some(exp_id), Some(exp_rev)) if exp_id == cur_id && exp_rev == cur_rev => {}
                _ => {
                    return Err(DbError::Conflict(
                        "Run changed on another device — refreshed.".into(),
                    ));
                }
            }
        }
        tx.execute(
            "UPDATE runs SET status = 'finished', updated_at = ?1
             WHERE player_id = ?2 AND status = 'active'",
            params![now, player_id],
        )?;
        tx.execute(
            "INSERT INTO runs (id, player_id, status, revision, state_json, pending_battle_id, last_fight_json, created_at, updated_at)
             VALUES (?1, ?2, 'active', 1, ?3, NULL, NULL, ?4, ?4)",
            params![run_id, player_id, state_json, now],
        )?;
        tx.commit()?;
        self.get_active_run(player_id)?
            .ok_or_else(|| DbError::Internal("newly created run missing".into()))
    }

    pub fn apply_shop_action(
        &mut self,
        player_id: &str,
        expected_run_id: &str,
        expected_revision: u64,
        action: ShopAction,
        now: i64,
    ) -> Result<RunSnapshot, DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, u64, String, Option<String>)> = tx
            .query_row(
                "SELECT id, revision, state_json, pending_battle_id
                 FROM runs
                 WHERE player_id = ?1 AND status = 'active'
                 ORDER BY updated_at DESC
                 LIMIT 1",
                params![player_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((run_id, revision, state_json, pending_battle_id)) = row else {
            return Err(DbError::NotFound("No active run.".into()));
        };
        if run_id != expected_run_id || revision != expected_revision {
            return Err(DbError::Conflict(
                "Run state changed on another device — refreshing.".into(),
            ));
        }
        if pending_battle_id.is_some() {
            return Err(DbError::Conflict(
                "Finish the current battle before shopping.".into(),
            ));
        }
        let mut run: Run = serde_json::from_str(&state_json)?;
        if !run.is_shopping() {
            return Err(DbError::Conflict("Run is not in shop phase.".into()));
        }
        run.shop
            .apply_action(action)
            .map_err(DbError::BadRequest)?;
        let next_json = serde_json::to_string(&run)?;
        tx.execute(
            "UPDATE runs SET state_json = ?1, revision = revision + 1, updated_at = ?2 WHERE id = ?3",
            params![next_json, now, run_id],
        )?;
        tx.commit()?;
        self.get_active_run(player_id)?
            .ok_or_else(|| DbError::Internal("updated run missing".into()))
    }

    pub fn submit_battle(
        &mut self,
        player: &PlayerInfo,
        expected_run_id: &str,
        expected_revision: u64,
        requested_fight: Fight,
        now: i64,
    ) -> Result<(RunSnapshot, TowerSummary), DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, u64, String, Option<String>)> = tx
            .query_row(
                "SELECT id, revision, state_json, pending_battle_id
                 FROM runs
                 WHERE player_id = ?1 AND status = 'active'
                 ORDER BY updated_at DESC
                 LIMIT 1",
                params![player.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((run_id, revision, state_json, pending_battle_id)) = row else {
            return Err(DbError::NotFound("No active run.".into()));
        };
        if run_id != expected_run_id || revision != expected_revision {
            return Err(DbError::Conflict(
                "Run state changed on another device — refreshing.".into(),
            ));
        }
        if pending_battle_id.is_some() {
            return Err(DbError::Conflict("A battle is already in progress.".into()));
        }

        let mut run: Run = serde_json::from_str(&state_json)?;
        if !run.is_shopping() {
            return Err(DbError::Conflict("Run is not ready for battle.".into()));
        }
        if run.shop.team.is_empty() {
            return Err(DbError::BadRequest(
                "Recruit at least one hero before battle.".into(),
            ));
        }

        let floor = run.shop.floor;
        let height: u32 = tx
            .query_row("SELECT COALESCE(MAX(floor), 3) FROM tower_floors", [], |r| {
                r.get::<_, u32>(0)
            })?
            .max(3);
        if floor > height {
            return Err(DbError::Conflict("Floor exceeds current tower height.".into()));
        }

        let floor_boss: Option<(Option<String>, Option<String>, Option<String>)> = tx
            .query_row(
                "SELECT boss_team_json, boss_player_id, boss_username
                 FROM tower_floors WHERE floor = ?1",
                params![floor],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let has_boss = floor_boss
            .as_ref()
            .is_some_and(|(team, _, _)| team.is_some());

        let fight = match requested_fight {
            Fight::Champion => {
                if floor != height {
                    return Err(DbError::Conflict(
                        "Tower summit grew — refreshed.".into(),
                    ));
                }
                Fight::Champion
            }
            Fight::Boss => {
                if floor == height {
                    return Err(DbError::Conflict(
                        "This floor is now the summit Final Battle — refreshed.".into(),
                    ));
                }
                if !has_boss {
                    return Err(DbError::BadRequest(
                        "Starter Ghost floors have no claimable Boss Battle.".into(),
                    ));
                }
                Fight::Boss
            }
            Fight::Climb => {
                if floor == height {
                    return Err(DbError::Conflict(
                        "You are at the summit — submit a Final Battle.".into(),
                    ));
                }
                Fight::Climb
            }
        };

        let (right_team, right_player_id, right_name): (Vec<Unit>, Option<String>, String) =
            match fight {
                Fight::Champion | Fight::Boss => match floor_boss {
                    Some((Some(json), pid, uname)) => (
                        decode_units_with_stats(&json)?,
                        pid,
                        uname.unwrap_or_else(|| "Champion".into()),
                    ),
                    _ => {
                        let starter = Tower::default();
                        (
                            starter.crown().to_vec(),
                            None,
                            format!("Ghosts (Floor {floor})"),
                        )
                    }
                },
                Fight::Climb => {
                    let starter = Tower::default();
                    if let Some(ghosts) = starter.initial_enemy(floor) {
                        (
                            ghosts.to_vec(),
                            None,
                            if ghosts.len() == 1 {
                                "Ghost".into()
                            } else {
                                format!("{} Ghosts", ghosts.len())
                            },
                        )
                    } else {
                        let mut stmt = tx.prepare(
                            "SELECT player_id, username, is_bot, team_json
                             FROM tower_challengers
                             WHERE floor = ?1
                             ORDER BY id DESC
                             LIMIT 40",
                        )?;
                        let rows: Vec<(Option<String>, String, i64, String)> = stmt
                            .query_map(params![floor], |r| {
                                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                            })?
                            .collect::<Result<Vec<_>, _>>()?;
                        drop(stmt);

                        let pick = pick_challenger(&rows, &player.id);
                        if let Some((pid, uname, team_json)) = pick {
                            (decode_units_with_stats(&team_json)?, pid, uname)
                        } else if let Some((Some(json), pid, uname)) = floor_boss {
                            (
                                decode_units_with_stats(&json)?,
                                pid,
                                uname.unwrap_or_else(|| "Floor Boss".into()),
                            )
                        } else {
                            return Err(DbError::Internal(format!(
                                "No opponent available on floor {floor}"
                            )));
                        }
                    }
                }
            };

        let Some((left_team, seed)) = run.begin_online_fight(fight) else {
            return Err(DbError::Conflict("Could not start battle.".into()));
        };

        let teams = [left_team.clone(), right_team.clone()];
        let counts = [left_team.len(), right_team.len()];
        let rounds = simulate(&teams, counts, seed);
        let outcome = rounds
            .last()
            .map(ResultKind::from_round)
            .unwrap_or(ResultKind::Draw);
        let turns = rounds.len() as u32;
        let won = outcome == ResultKind::Win;

        let battle_id = random_short_id(8);
        let left_json = serde_json::to_string(&left_team)?;
        let right_json = serde_json::to_string(&right_team)?;
        tx.execute(
            "INSERT INTO battles (id, floor, fight_kind, left_player_id, left_name, right_player_id, right_name,
                                  left_team_json, right_team_json, seed, outcome, turns, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                battle_id,
                floor,
                fight_to_str(fight),
                player.id,
                player.username,
                right_player_id,
                right_name,
                left_json,
                right_json,
                seed,
                result_to_str(outcome),
                turns,
                now
            ],
        )?;

        // Apply Tower consequences atomically with battle resolution so concurrent
        // Boss / Champion fights always face the true live defender and never create
        // duplicate floors or displace a winner who wasn't fought.
        match fight {
            Fight::Climb => {
                if floor >= 4 {
                    tx.execute(
                        "INSERT INTO tower_challengers (floor, player_id, username, is_bot, team_json, created_at)
                         VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                        params![floor, player.id, player.username, left_json, now],
                    )?;
                    tx.execute(
                        "DELETE FROM tower_challengers
                         WHERE floor = ?1 AND id NOT IN (
                           SELECT id FROM tower_challengers WHERE floor = ?1 ORDER BY id DESC LIMIT ?2
                         )",
                        params![floor, MAX_CHALLENGERS_PER_FLOOR],
                    )?;
                }
            }
            Fight::Boss => {
                if won {
                    tx.execute(
                        "UPDATE tower_floors
                         SET boss_team_json = ?1, boss_player_id = ?2, boss_username = ?3,
                             boss_is_bot = 0, boss_claimed_at = ?4, boss_defenses = 0
                         WHERE floor = ?5",
                        params![left_json, player.id, player.username, now, floor],
                    )?;
                    tx.execute(
                        "INSERT INTO tower_activity (kind, floor, winner_id, winner_name, loser_name, battle_id, created_at)
                         VALUES ('boss', ?1, ?2, ?3, ?4, ?5, ?6)",
                        params![floor, player.id, player.username, right_name, battle_id, now],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE tower_floors SET boss_defenses = boss_defenses + 1 WHERE floor = ?1",
                        params![floor],
                    )?;
                }
            }
            Fight::Champion => {
                if won {
                    let new_floor = height + 1;
                    tx.execute(
                        "INSERT INTO tower_floors (floor, boss_team_json, boss_player_id, boss_username,
                                                   boss_is_bot, boss_claimed_at, boss_defenses)
                         VALUES (?1, ?2, ?3, ?4, 0, ?5, 0)",
                        params![new_floor, left_json, player.id, player.username, now],
                    )?;
                    if floor >= 4 {
                        tx.execute(
                            "INSERT INTO tower_challengers (floor, player_id, username, is_bot, team_json, created_at)
                             VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                            params![floor, player.id, player.username, left_json, now],
                        )?;
                    }
                    tx.execute(
                        "INSERT INTO tower_activity (kind, floor, winner_id, winner_name, loser_name, battle_id, created_at)
                         VALUES ('champion', ?1, ?2, ?3, ?4, ?5, ?6)",
                        params![new_floor, player.id, player.username, right_name, battle_id, now],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE tower_floors SET boss_defenses = boss_defenses + 1 WHERE floor = ?1",
                        params![floor],
                    )?;
                }
            }
        }

        let next_json = serde_json::to_string(&run)?;
        tx.execute(
            "UPDATE runs SET state_json = ?1, pending_battle_id = ?2, revision = revision + 1, updated_at = ?3 WHERE id = ?4",
            params![next_json, battle_id, now, run_id],
        )?;
        tx.commit()?;
        let snap = self
            .get_active_run(&player.id)?
            .ok_or_else(|| DbError::Internal("run missing after submit".into()))?;
        let tower = self.tower_summary()?;
        Ok((snap, tower))
    }

    pub fn settle_battle(
        &mut self,
        player: &PlayerInfo,
        expected_run_id: &str,
        expected_revision: u64,
        expected_battle_id: &str,
        now: i64,
    ) -> Result<(RunSnapshot, TowerSummary), DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, u64, String, Option<String>)> = tx
            .query_row(
                "SELECT id, revision, state_json, pending_battle_id
                 FROM runs
                 WHERE player_id = ?1 AND status = 'active'
                 ORDER BY updated_at DESC
                 LIMIT 1",
                params![player.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((run_id, revision, state_json, pending_battle_id)) = row else {
            return Err(DbError::NotFound("No active run.".into()));
        };
        if run_id != expected_run_id || revision != expected_revision {
            return Err(DbError::Conflict(
                "Run state changed on another device — refreshing.".into(),
            ));
        }
        let Some(battle_id) = pending_battle_id else {
            return Err(DbError::Conflict("No pending battle to settle.".into()));
        };
        if expected_battle_id.is_empty() || battle_id != expected_battle_id {
            return Err(DbError::Conflict(
                "Pending battle changed — refreshing.".into(),
            ));
        }

        let (floor, fight_str, right_name, outcome_str): (u32, String, String, String) = tx
            .query_row(
                "SELECT floor, fight_kind, right_name, outcome FROM battles WHERE id = ?1",
                params![battle_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
        let fight = parse_fight(&fight_str)?;
        let outcome = parse_result(&outcome_str)?;

        let mut run: Run = serde_json::from_str(&state_json)?;
        let Some((settled_fight, _team, _won)) = run.settle_online(outcome) else {
            return Err(DbError::Conflict("Run has no active fight to settle.".into()));
        };
        debug_assert_eq!(settled_fight, fight);

        let last_fight = LastFightInfo {
            kind: fight,
            outcome,
            floor,
            battle_id,
            opponent_name: right_name,
        };
        let last_fight_json = serde_json::to_string(&last_fight)?;
        let next_json = serde_json::to_string(&run)?;
        tx.execute(
            "UPDATE runs
             SET state_json = ?1, pending_battle_id = NULL, last_fight_json = ?2,
                 revision = revision + 1, updated_at = ?3
             WHERE id = ?4",
            params![next_json, last_fight_json, now, run_id],
        )?;
        tx.commit()?;

        let snap = self
            .get_active_run(&player.id)?
            .ok_or_else(|| DbError::Internal("run missing after settle".into()))?;
        let tower = self.tower_summary()?;
        Ok((snap, tower))
    }
}

/// Decode serialized units while synchronizing `hero.pwr`/`hero.hp` from `Unit.stats`
/// so legacy recipe entries without explicit stat overrides preserve exact stats.
fn decode_units_with_stats(json: &str) -> Result<Vec<Unit>, DbError> {
    let mut units: Vec<Unit> = serde_json::from_str(json)?;
    for u in &mut units {
        if let Some(ref mut hero) = u.hero {
            hero.pwr = u.stats.power;
            hero.hp = u.stats.health;
        }
    }
    Ok(units)
}

#[derive(Debug)]
pub enum TelegramPollState {
    Waiting,
    Declined,
    Expired,
    Ready(PlayerInfo, String),
}

fn pick_challenger(
    rows: &[(Option<String>, String, i64, String)],
    self_player_id: &str,
) -> Option<(Option<String>, String, String)> {
    if rows.is_empty() {
        return None;
    }
    let humans: Vec<&(Option<String>, String, i64, String)> = rows
        .iter()
        .filter(|(pid, _, is_bot, _)| *is_bot == 0 && pid.as_deref() != Some(self_player_id))
        .collect();
    let bots: Vec<&(Option<String>, String, i64, String)> =
        rows.iter().filter(|(_, _, is_bot, _)| *is_bot != 0).collect();

    let pool: Vec<&(Option<String>, String, i64, String)> = if !humans.is_empty() && !bots.is_empty() {
        // 75% human opponents once real players exist on this floor, 25% bots.
        if (OsRng.next_u32() % 4) < 3 {
            humans
        } else {
            bots
        }
    } else if !humans.is_empty() {
        humans
    } else if !bots.is_empty() {
        bots
    } else {
        rows.iter().collect()
    };

    let idx = (OsRng.next_u64() as usize) % pool.len();
    let (pid, uname, _, json) = pool[idx];
    Some((pid.clone(), uname.clone(), json.clone()))
}

fn fight_to_str(f: Fight) -> &'static str {
    match f {
        Fight::Climb => "climb",
        Fight::Boss => "boss",
        Fight::Champion => "champion",
    }
}

fn parse_fight(s: &str) -> Result<Fight, DbError> {
    match s {
        "climb" => Ok(Fight::Climb),
        "boss" => Ok(Fight::Boss),
        "champion" => Ok(Fight::Champion),
        other => Err(DbError::Internal(format!("invalid fight kind {other}"))),
    }
}

fn result_to_str(r: ResultKind) -> &'static str {
    match r {
        ResultKind::Win => "win",
        ResultKind::Loss => "loss",
        ResultKind::Draw => "draw",
        ResultKind::Stalled => "stalled",
    }
}

fn parse_result(s: &str) -> Result<ResultKind, DbError> {
    match s {
        "win" => Ok(ResultKind::Win),
        "loss" => Ok(ResultKind::Loss),
        "draw" => Ok(ResultKind::Draw),
        "stalled" => Ok(ResultKind::Stalled),
        other => Err(DbError::Internal(format!("invalid battle outcome {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_core::tier_one::hero;

    fn set_run_floor_and_team(db: &mut Db, player_id: &str, floor: u32, lvl: u32) -> (String, u64) {
        let snap = db.get_active_run(player_id).unwrap().unwrap();
        let mut run = Run::new(42, PLAYTEST);
        run.shop.floor = floor;
        let mut unit = hero("Fighter").to_fused();
        for _ in 1..lvl {
            unit.add_lvl();
        }
        run.shop.team = vec![unit.clone(), unit.clone(), unit];
        let json = serde_json::to_string(&run).unwrap();
        db.conn
            .execute(
                "UPDATE runs SET state_json = ?1 WHERE id = ?2",
                params![json, snap.id],
            )
            .unwrap();
        (snap.id, snap.revision)
    }

    #[test]
    fn concurrent_floor_4_boss_and_floor_10_champion_update_atomically_on_submit() {
        let mut db = Db::open_in_memory().unwrap();
        let now = now_unix();
        let (p1, _) = db.create_guest_and_session("Alpha", now).unwrap();
        let (p2, _) = db.create_guest_and_session("Beta", now).unwrap();
        db.start_or_resume_run(&p1.id, false, None, None, now).unwrap();
        db.start_or_resume_run(&p2.id, false, None, None, now).unwrap();

        // Both challenge Floor 4 Boss before either calls settle:
        // Alpha beats bot boss; Beta must face Alpha (not the displaced bot).
        let (r1, rev1) = set_run_floor_and_team(&mut db, &p1.id, 4, 40);
        let (r2, rev2) = set_run_floor_and_team(&mut db, &p2.id, 4, 15);

        let (s1, _) = db.submit_battle(&p1, &r1, rev1, Fight::Boss, now).unwrap();
        let b1 = s1.pending_battle.as_ref().unwrap();
        assert_eq!(b1.outcome, ResultKind::Win);
        assert!(b1.right_name.starts_with("bot-"));

        // Before Alpha even clicks Finish, Beta submits Floor 4 Boss -> must face Alpha!
        let (s2, _) = db.submit_battle(&p2, &r2, rev2, Fight::Boss, now).unwrap();
        let b2 = s2.pending_battle.as_ref().unwrap();
        assert_eq!(b2.right_name, "Alpha");
        assert_eq!(b2.outcome, ResultKind::Loss);

        // Alpha still holds Floor 4 boss with 1 defense after both settle.
        db.settle_battle(&p1, &r1, s1.revision, &b1.id, now).unwrap();
        db.settle_battle(&p2, &r2, s2.revision, &b2.id, now).unwrap();
        let (boss_name, defenses): (String, u32) = db
            .conn
            .query_row(
                "SELECT boss_username, boss_defenses FROM tower_floors WHERE floor = 4",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(boss_name, "Alpha");
        assert_eq!(defenses, 1);

        // Concurrent Floor 10 summit: Alpha wins -> tower grows to 11 immediately;
        // Beta's stale Final Battle (Fight::Champion) on Floor 10 is rejected with Conflict
        // instead of silently becoming a Climb or creating phantom Floor 12!
        let cur1 = db.get_active_run(&p1.id).unwrap().unwrap();
        let cur2 = db.get_active_run(&p2.id).unwrap().unwrap();
        db.start_or_resume_run(&p1.id, true, Some(&cur1.id), Some(cur1.revision), now).unwrap();
        db.start_or_resume_run(&p2.id, true, Some(&cur2.id), Some(cur2.revision), now).unwrap();
        let (r1, rev1) = set_run_floor_and_team(&mut db, &p1.id, 10, 50);
        let (r2, rev2) = set_run_floor_and_team(&mut db, &p2.id, 10, 50);

        let (s1, t1) = db.submit_battle(&p1, &r1, rev1, Fight::Champion, now).unwrap();
        assert_eq!(s1.pending_battle.as_ref().unwrap().fight_kind, Fight::Champion);
        assert_eq!(t1.height, 11);
        assert_eq!(t1.crown.owner_name, "Alpha");

        let stale_champ = db.submit_battle(&p2, &r2, rev2, Fight::Champion, now);
        assert!(matches!(stale_champ, Err(DbError::Conflict(_))));
        assert_eq!(db.tower_height().unwrap(), 11);
    }
}
