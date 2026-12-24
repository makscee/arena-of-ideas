//! SQLite store for Arena of Ideas online mode (accounts, sessions, Telegram
//! deep-link auth, Ability Chains schema guard, and clean reset).
use arena_core::chains::tower::ChainTowerSeed;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{RngCore, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const ABILITY_CHAINS_SCHEMA_KIND: &str = "ability_chains_v1";
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;
pub const TELEGRAM_CODE_TTL_SECS: i64 = 10 * 60;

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
pub struct CleanResetReport {
    pub db_path: String,
    pub schema_kind: String,
    pub seed_source: String,
    pub tower_height: u32,
    pub seeded_challengers: u64,
    pub human_players: u64,
    pub sessions: u64,
    pub telegram_codes: u64,
    pub runs: u64,
    pub battles: u64,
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
pub enum TelegramPollState {
    Waiting,
    Declined,
    Expired,
    Ready(PlayerInfo, String),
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

pub fn sanitize_telegram_name(
    first_name: &str,
    last_name: Option<&str>,
    username: Option<&str>,
) -> String {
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
    if lower.starts_with("bot-")
        || matches!(lower.as_str(), "bot" | "ghost" | "ghosts" | "admin" | "system")
    {
        candidate = format!("Tg {candidate}")
            .chars()
            .take(20)
            .collect::<String>()
            .trim()
            .to_owned();
    }
    candidate
}

pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        Self::open_with_seed(path, None)
    }

    pub fn open_with_seed(path: &Path, seed: Option<&ChainTowerSeed>) -> Result<Self, DbError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| DbError::Internal(format!("create db dir: {e}")))?;
        }
        let conn = Connection::open(path)?;
        let mut db = Self { conn };
        db.init(seed)?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        Self::open_in_memory_with_seed(None)
    }

    pub fn open_in_memory_with_seed(seed: Option<&ChainTowerSeed>) -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let mut db = Self { conn };
        db.init(seed)?;
        Ok(db)
    }

    /// Explicit one-time clean reset of a SQLite Arena database file (`makscee/games#153`, `#161`).
    ///
    /// Removes ONLY the target SQLite file and its `-wal`/`-shm` sidecars, creates a fresh
    /// `ability_chains_v1` database, and seeds a fresh 10-floor legal bot-built Tower (no Ghosts).
    /// Never touches deployment config, Telegram credentials, launchd plists, or unrelated files.
    pub fn clean_reset_file(
        path: &Path,
        seed: Option<&ChainTowerSeed>,
    ) -> Result<CleanResetReport, DbError> {
        if path.as_os_str() == ":memory:" {
            return Err(DbError::BadRequest(
                "clean_reset_file requires a filesystem SQLite path, not :memory:.".into(),
            ));
        }
        if path.is_dir() {
            return Err(DbError::BadRequest(format!(
                "refusing to reset directory path: {}",
                path.display()
            )));
        }
        if let Some(seed) = seed {
            seed.validate_launch_10().map_err(DbError::BadRequest)?;
        }

        let sidecars = [
            path.to_path_buf(),
            Path::new(&format!("{}-wal", path.display())).to_path_buf(),
            Path::new(&format!("{}-shm", path.display())).to_path_buf(),
        ];
        for file in &sidecars {
            match std::fs::remove_file(file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(DbError::Internal(format!(
                        "remove {} during clean reset: {e}",
                        file.display()
                    )));
                }
            }
        }

        let db = Self::open_with_seed(path, seed)?;
        db.clean_reset_report(path)
    }

    pub fn clean_reset_report(&self, path: &Path) -> Result<CleanResetReport, DbError> {
        let schema_kind = self
            .meta_value("schema_kind")?
            .unwrap_or_else(|| ABILITY_CHAINS_SCHEMA_KIND.to_owned());
        let seed_source = self
            .meta_value("seed_source")?
            .unwrap_or_else(|| "unknown".to_owned());
        let tower_height = self.chain_tower_height()?;
        let seeded_challengers: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM chain_tower_challengers",
            [],
            |r| r.get(0),
        )?;
        let human_players: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM players WHERE is_bot = 0",
            [],
            |r| r.get(0),
        )?;
        let sessions: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))?;
        let telegram_codes: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM telegram_codes", [], |r| r.get(0))?;
        let runs: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM chain_runs", [], |r| r.get(0))?;
        let battles: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM chain_battles", [], |r| r.get(0))?;
        Ok(CleanResetReport {
            db_path: path.display().to_string(),
            schema_kind,
            seed_source,
            tower_height,
            seeded_challengers: seeded_challengers.max(0) as u64,
            human_players: human_players.max(0) as u64,
            sessions: sessions.max(0) as u64,
            telegram_codes: telegram_codes.max(0) as u64,
            runs: runs.max(0) as u64,
            battles: battles.max(0) as u64,
        })
    }

    pub fn meta_value(&self, key: &str) -> Result<Option<String>, DbError> {
        let has_meta: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'arena_meta'",
            [],
            |r| r.get(0),
        )?;
        if has_meta == 0 {
            return Ok(None);
        }
        self.conn
            .query_row(
                "SELECT value FROM arena_meta WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(DbError::from)
    }

    fn reject_legacy_db_without_clean_reset(&self) -> Result<(), DbError> {
        let legacy_tables: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type = 'table' AND name IN ('runs', 'tower_floors', 'tower_challengers', 'battles', 'tower_activity')",
            [],
            |r| r.get(0),
        )?;
        if legacy_tables == 0 {
            return Ok(());
        }
        let schema_kind = self.meta_value("schema_kind")?;
        if schema_kind.as_deref() == Some(ABILITY_CHAINS_SCHEMA_KIND) {
            return Ok(());
        }
        Err(DbError::Internal(
            "Legacy pre-Ability-Chains Arena database detected; refusing automatic wipe or migration. \
             Run the explicit one-time clean reset procedure (scripts/clean-reset-arena-db.sh) before launching Ability Chains."
                .into(),
        ))
    }

    fn init(&mut self, seed: Option<&ChainTowerSeed>) -> Result<(), DbError> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        self.reject_legacy_db_without_clean_reset()?;

        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS arena_meta (
               key TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );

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
             );",
        )?;
        self.init_chains(seed)?;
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

    pub fn username_taken(
        &self,
        username: &str,
        exclude_player_id: Option<&str>,
    ) -> Result<bool, DbError> {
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
        // Keep floor boss & challenger display labels in sync with renamed player.
        tx.execute(
            "UPDATE chain_tower_floors SET boss_username = ?1 WHERE boss_player_id = ?2",
            params![username, player_id],
        )?;
        tx.execute(
            "UPDATE chain_tower_challengers SET username = ?1 WHERE player_id = ?2",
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

    pub fn resolve_session(
        &mut self,
        raw_token: &str,
        now: i64,
    ) -> Result<Option<PlayerInfo>, DbError> {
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
}

pub(crate) fn pick_challenger(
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

    let pool: Vec<&(Option<String>, String, i64, String)> =
        if !humans.is_empty() && !bots.is_empty() {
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
