//! SQLite persistence and core Async PvP service (`AsyncPvpService`) for the 3×3 Flip-Reveal
//! Chain Grid (`makscee/games#50` §5, Slice 2 `makscee/games#52`).
//!
//! Manages:
//! - Immutable `card_archive` storing every card definition per `pool_version` permanently
//! - Strict `pool_version` matchmaking for Rounds 1–7 with automatic deterministic 6-archetype
//!   bot ghost seeding on fresh rotations (`< 20` player ghosts)
//! - Locked 24h Daily Champion per `(day_key, pool_version)`, pinned per run at Round 1
//! - Round 8 Crown Fight deterministic verification + pairwise Contender Pool ranking
//! - Live Top-3 Contenders visibility gate (hidden before first Champion defeat, visible after)
//! - Deterministic nightly coronation rollover (`coronate`)

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use rusqlite::{Connection, OptionalExtension, params};

use crate::grid_cards::{GridCardDef, GridCatalog};
use crate::grid_run::MAX_ROUNDS;

use super::protocol::{
    AsyncPvpError, ChampionRecord, ChampionResponse, ContenderRecord, ContendersResponse,
    CoronationRequest, CoronationResponse, CrownSubmitRequest, CrownSubmitResponse,
    DEFAULT_POOL_VERSION, FetchGhostResponse, GhostRecord, GhostSource, GridBoardSnapshot,
    HealthResponse, MIN_PLAYER_GHOSTS_FOR_ROTATION, SubmitGhostRequest, SubmitGhostResponse,
    next_utc_day_key, now_unix_secs, parse_utc_day_key, prev_utc_day_key, utc_day_key_from_unix,
};
use super::scoring::{ContenderInput, rank_contenders, verify_crown_victory};
use super::seed::{seeded_archetype_ghosts, seeded_daily_champion, seeded_ghost_for_round};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS card_archive (
    pool_version TEXT NOT NULL,
    card_id TEXT NOT NULL,
    definition_json TEXT NOT NULL,
    archived_at_unix INTEGER NOT NULL,
    PRIMARY KEY (pool_version, card_id)
);

CREATE TABLE IF NOT EXISTS daily_champions (
    day_key TEXT NOT NULL,
    pool_version TEXT NOT NULL,
    champion_id TEXT NOT NULL UNIQUE,
    player_tag TEXT NOT NULL,
    board_json TEXT NOT NULL,
    crowned_at_unix INTEGER NOT NULL,
    is_seeded_default INTEGER NOT NULL,
    reign_record TEXT NOT NULL,
    PRIMARY KEY (day_key, pool_version)
);

CREATE TABLE IF NOT EXISTS ghosts (
    ghost_id TEXT PRIMARY KEY,
    day_key TEXT NOT NULL,
    pool_version TEXT NOT NULL,
    round INTEGER NOT NULL,
    card_count INTEGER NOT NULL,
    is_bot INTEGER NOT NULL DEFAULT 0,
    player_tag TEXT NOT NULL,
    run_id TEXT,
    board_json TEXT NOT NULL,
    created_at_unix INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ghosts_pool_round
    ON ghosts (pool_version, round, is_bot, created_at_unix);

CREATE TABLE IF NOT EXISTS contenders (
    contender_id TEXT PRIMARY KEY,
    day_key TEXT NOT NULL,
    pool_version TEXT NOT NULL,
    champion_id TEXT NOT NULL,
    player_tag TEXT NOT NULL,
    run_id TEXT,
    board_json TEXT NOT NULL,
    submitted_at_unix INTEGER NOT NULL,
    wins INTEGER NOT NULL DEFAULT 0,
    losses INTEGER NOT NULL DEFAULT 0,
    draws INTEGER NOT NULL DEFAULT 0,
    matches_played INTEGER NOT NULL DEFAULT 0,
    win_rate_bps INTEGER NOT NULL DEFAULT 10000,
    rank INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_contenders_day_pool_rank
    ON contenders (day_key, pool_version, rank);
"#;

pub type ClockFn = Arc<dyn Fn() -> i64 + Send + Sync>;

struct ActivePool {
    pool_version: String,
    catalog: GridCatalog,
}

/// Thread-safe SQLite-backed Async PvP service shared by the HTTP server and CLI tools.
pub struct AsyncPvpService {
    conn: Mutex<Connection>,
    active: RwLock<ActivePool>,
    clock: ClockFn,
    fixed_day_override: Option<String>,
    id_seq: AtomicU64,
}

impl AsyncPvpService {
    /// Opens (or creates) a file-backed SQLite database (or `":memory:"`) pinned to `DEFAULT_POOL_VERSION`.
    pub fn open(path: impl AsRef<Path>, catalog: GridCatalog) -> Result<Self, AsyncPvpError> {
        Self::open_with_pool_version(path, DEFAULT_POOL_VERSION, catalog)
    }

    pub fn open_with_pool_version(
        path: impl AsRef<Path>,
        pool_version: impl Into<String>,
        catalog: GridCatalog,
    ) -> Result<Self, AsyncPvpError> {
        let pv = pool_version.into();
        if pv.trim().is_empty() {
            return Err(AsyncPvpError::EmptyPoolVersion);
        }
        let p = path.as_ref();
        let conn = if p == Path::new(":memory:") {
            Connection::open_in_memory()
        } else {
            if let Some(parent) = p.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| AsyncPvpError::Storage(format!("create db dir: {e}")))?;
            }
            Connection::open(p)
        }
        .map_err(|e| AsyncPvpError::Storage(format!("open sqlite: {e}")))?;

        if p != Path::new(":memory:") {
            conn.pragma_update(None, "journal_mode", "WAL")
                .map_err(|e| AsyncPvpError::Storage(format!("enable WAL: {e}")))?;
        }
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| AsyncPvpError::Storage(format!("enable foreign_keys: {e}")))?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| AsyncPvpError::Storage(format!("init schema: {e}")))?;

        let clock: ClockFn = Arc::new(now_unix_secs);
        let now = clock();
        archive_catalog_immutable(&conn, &pv, &catalog, now)?;
        let day_key = utc_day_key_from_unix(now);
        ensure_seeded_bots_for_pool(&conn, &catalog, &pv, &day_key, now)?;

        Ok(Self {
            conn: Mutex::new(conn),
            active: RwLock::new(ActivePool {
                pool_version: pv,
                catalog,
            }),
            clock,
            fixed_day_override: None,
            id_seq: AtomicU64::new(1),
        })
    }

    pub fn open_in_memory(catalog: GridCatalog) -> Result<Self, AsyncPvpError> {
        Self::open(":memory:", catalog)
    }

    pub fn open_in_memory_with_pool_version(
        pool_version: impl Into<String>,
        catalog: GridCatalog,
    ) -> Result<Self, AsyncPvpError> {
        Self::open_with_pool_version(":memory:", pool_version, catalog)
    }

    pub fn with_clock(mut self, clock: ClockFn) -> Self {
        self.clock = clock;
        self
    }

    pub fn with_fixed_day(mut self, day_key: impl Into<String>) -> Result<Self, AsyncPvpError> {
        let key = day_key.into();
        parse_utc_day_key(&key)?;
        self.fixed_day_override = Some(key);
        Ok(self)
    }

    pub fn active_pool_version(&self) -> String {
        self.active
            .read()
            .expect("active pool lock")
            .pool_version
            .clone()
    }

    pub fn active_catalog(&self) -> GridCatalog {
        self.active
            .read()
            .expect("active pool lock")
            .catalog
            .clone()
    }

    /// Rolls over the active pool for NEW runs to `new_pool_version` with `new_catalog`.
    /// Retired card definitions remain permanently in `card_archive` so in-progress runs pinned to
    /// older `(pool_version, champion_id)` pairs keep working without interruption.
    pub fn rotate_pool(
        &self,
        new_pool_version: impl Into<String>,
        new_catalog: GridCatalog,
    ) -> Result<(), AsyncPvpError> {
        let pv = new_pool_version.into();
        if pv.trim().is_empty() {
            return Err(AsyncPvpError::EmptyPoolVersion);
        }
        let now = self.now_unix();
        let day_key = self.current_day_key();
        {
            let conn = self.lock_conn()?;
            archive_catalog_immutable(&conn, &pv, &new_catalog, now)?;
            ensure_seeded_bots_for_pool(&conn, &new_catalog, &pv, &day_key, now)?;
        }
        let mut active = self.active.write().expect("active pool lock");
        active.pool_version = pv;
        active.catalog = new_catalog;
        Ok(())
    }

    /// Loads the immutable archived [`GridCatalog`] for `pool_version` from `card_archive`.
    pub fn archived_catalog(&self, pool_version: &str) -> Result<GridCatalog, AsyncPvpError> {
        let conn = self.lock_conn()?;
        load_archived_catalog(&conn, pool_version)
    }

    pub fn now_unix(&self) -> i64 {
        (self.clock)()
    }

    pub fn current_day_key(&self) -> String {
        if let Some(ref fixed) = self.fixed_day_override {
            fixed.clone()
        } else {
            utc_day_key_from_unix(self.now_unix())
        }
    }

    fn next_id(&self, prefix: &str) -> String {
        let seq = self.id_seq.fetch_add(1, Ordering::Relaxed);
        let ts = self.now_unix().max(0);
        format!("{prefix}-{ts}-{seq:06}")
    }

    fn lock_conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, AsyncPvpError> {
        self.conn
            .lock()
            .map_err(|_| AsyncPvpError::Storage("sqlite mutex poisoned".into()))
    }

    pub fn health(&self) -> Result<HealthResponse, AsyncPvpError> {
        let day_key = self.current_day_key();
        let pv = self.active_pool_version();
        let cat = self.active_catalog();
        let conn = self.lock_conn()?;
        let champion = self.get_or_init_champion_locked(&conn, &day_key, &pv, &cat)?;
        Ok(HealthResponse {
            status: "ok".to_string(),
            day_key,
            pool_version: pv,
            catalog_cards: cat.cards.len(),
            champion_id: champion.champion_id,
        })
    }

    /// Returns a locked 24h Daily Champion.
    /// - If `champion_id` is supplied, looks up that exact pinned champion (even from an earlier day/pool).
    /// - Else returns/locks the champion for `(day_key, pool_version)` (defaulting to today & active pool).
    pub fn get_champion(
        &self,
        day_key: Option<&str>,
        pool_version: Option<&str>,
        champion_id: Option<&str>,
    ) -> Result<ChampionResponse, AsyncPvpError> {
        let conn = self.lock_conn()?;
        let champion = if let Some(cid) = champion_id {
            load_champion_by_id(&conn, cid)?
                .ok_or_else(|| AsyncPvpError::NotFound(format!("champion '{cid}'")))?
        } else {
            let dk = match day_key {
                Some(k) => {
                    parse_utc_day_key(k)?;
                    k.to_string()
                }
                None => self.current_day_key(),
            };
            let pv = pool_version
                .map(str::to_string)
                .unwrap_or_else(|| self.active_pool_version());
            let cat = load_archived_catalog(&conn, &pv)?;
            self.get_or_init_champion_locked(&conn, &dk, &pv, &cat)?
        };

        let contender_count =
            count_contenders_for_day_pool(&conn, &champion.day_key, &champion.pool_version)?;
        Ok(ChampionResponse {
            champion,
            champion_beaten_today: contender_count > 0,
            contender_count,
        })
    }

    /// Stores a validated Round 1–7 3×3 board snapshot into the blind same-round ghost pool for
    /// its pinned `pool_version`.
    pub fn submit_ghost(
        &self,
        req: SubmitGhostRequest,
    ) -> Result<SubmitGhostResponse, AsyncPvpError> {
        let conn = self.lock_conn()?;
        let pv = req.board.pool_version.trim().to_string();
        if pv.is_empty() {
            return Err(AsyncPvpError::EmptyPoolVersion);
        }
        let cat = load_archived_catalog(&conn, &pv)?;
        let board = req.board.validate_for_range(&cat, 1, MAX_ROUNDS - 1)?;
        let day_key = self.current_day_key();
        let ghost_id = self.next_id("ghost");
        let now = self.now_unix();
        let card_count = board.card_count();
        let board_json = serde_json::to_string(&board)
            .map_err(|e| AsyncPvpError::Storage(format!("serialize ghost board: {e}")))?;

        conn.execute(
            "INSERT INTO ghosts (ghost_id, day_key, pool_version, round, card_count, is_bot, player_tag, run_id, board_json, created_at_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?9)",
            params![
                ghost_id,
                day_key,
                board.pool_version,
                board.round,
                card_count as i64,
                board.player_tag,
                req.run_id,
                board_json,
                now,
            ],
        )
        .map_err(|e| AsyncPvpError::Storage(format!("insert ghost: {e}")))?;

        Ok(SubmitGhostResponse {
            ghost_id,
            round: board.round,
            pool_version: board.pool_version,
            card_count,
            stored: true,
        })
    }

    /// Fetches a blind same-round ghost strictly within `pool_version` for `round` (`1..=7`).
    /// Fresh rotations (`< 20` player ghosts) automatically seed deterministic 6-archetype bot
    /// ghosts for that `pool_version`.
    pub fn fetch_ghost(
        &self,
        round: u32,
        pool_version: Option<&str>,
        target_cards: Option<usize>,
        exclude_player: Option<&str>,
        exclude_run: Option<&str>,
        seed: u64,
    ) -> Result<FetchGhostResponse, AsyncPvpError> {
        if !(1..MAX_ROUNDS).contains(&round) {
            return Err(AsyncPvpError::InvalidRound {
                round,
                min: 1,
                max: MAX_ROUNDS - 1,
            });
        }
        let pv = pool_version
            .map(str::to_string)
            .unwrap_or_else(|| self.active_pool_version());
        let conn = self.lock_conn()?;
        let cat = load_archived_catalog(&conn, &pv)?;

        let mut stmt = conn
            .prepare(
                "SELECT ghost_id, player_tag, run_id, card_count, is_bot, board_json
                 FROM ghosts
                 WHERE pool_version = ?1 AND round = ?2
                 ORDER BY is_bot ASC, created_at_unix DESC, ghost_id ASC",
            )
            .map_err(|e| AsyncPvpError::Storage(format!("prepare ghost query: {e}")))?;

        let rows = stmt
            .query_map(params![&pv, round], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, i64>(3)? as usize,
                    row.get::<_, i64>(4)? != 0,
                    row.get::<_, String>(5)?,
                ))
            })
            .map_err(|e| AsyncPvpError::Storage(format!("query ghosts: {e}")))?;

        let mut all_rows = Vec::new();
        for item in rows {
            all_rows
                .push(item.map_err(|e| AsyncPvpError::Storage(format!("read ghost row: {e}")))?);
        }

        let player_pool_size = all_rows.iter().filter(|r| !r.4).count();
        let auto_seeded_bots_active = player_pool_size < MIN_PLAYER_GHOSTS_FOR_ROTATION;
        let pool_size = all_rows.len();

        // Filter out caller's own run & player tag from player ghosts.
        let player_candidates: Vec<_> = all_rows
            .iter()
            .filter(|(_, ptag, rid, _, is_bot, _)| {
                if *is_bot {
                    return false;
                }
                if let (Some(ex_run), Some(row_run)) = (exclude_run, rid.as_deref())
                    && ex_run == row_run
                {
                    return false;
                }
                if let Some(ex_player) = exclude_player
                    && !ex_player.is_empty()
                    && ex_player.eq_ignore_ascii_case(ptag)
                {
                    return false;
                }
                true
            })
            .collect();

        if !player_candidates.is_empty() {
            let pick = if let Some(wanted) = target_cards {
                let min_diff = player_candidates
                    .iter()
                    .map(|r| r.3.abs_diff(wanted))
                    .min()
                    .unwrap_or(0);
                let best: Vec<_> = player_candidates
                    .into_iter()
                    .filter(|r| r.3.abs_diff(wanted) == min_diff)
                    .collect();
                best[(seed as usize) % best.len()]
            } else {
                player_candidates[(seed as usize) % player_candidates.len()]
            };
            let board: GridBoardSnapshot = serde_json::from_str(&pick.5)
                .map_err(|e| AsyncPvpError::Storage(format!("deserialize ghost board: {e}")))?;
            return Ok(FetchGhostResponse {
                ghost: GhostRecord {
                    ghost_id: pick.0.clone(),
                    round,
                    pool_version: pv,
                    player_tag: pick.1.clone(),
                    board,
                    source: GhostSource::PlayerPool,
                },
                pool_size,
                player_pool_size,
                auto_seeded_bots_active,
            });
        }

        // Fresh rotation (< 20 player ghosts) or no eligible player ghost: serve compatible seeded bot ghost.
        let bot_candidates: Vec<_> = all_rows.iter().filter(|r| r.4).collect();
        let ghost = if !bot_candidates.is_empty() {
            let pick = bot_candidates[(seed as usize) % bot_candidates.len()];
            let board: GridBoardSnapshot = serde_json::from_str(&pick.5)
                .map_err(|e| AsyncPvpError::Storage(format!("deserialize bot ghost board: {e}")))?;
            GhostRecord {
                ghost_id: pick.0.clone(),
                round,
                pool_version: pv,
                player_tag: pick.1.clone(),
                board,
                source: GhostSource::SeededBot,
            }
        } else {
            seeded_ghost_for_round(&cat, &pv, round, seed)
        };

        Ok(FetchGhostResponse {
            ghost,
            pool_size,
            player_pool_size,
            auto_seeded_bots_active,
        })
    }

    /// Verifies a Round 8 Crown Fight board against the run's pinned `(pool_version, champion_id)`
    /// using the immutable `card_archive` catalog for that `pool_version`.
    pub fn submit_crown(
        &self,
        req: CrownSubmitRequest,
    ) -> Result<CrownSubmitResponse, AsyncPvpError> {
        parse_utc_day_key(&req.day_key)?;
        let pv = req.pool_version.trim().to_string();
        if pv.is_empty() {
            return Err(AsyncPvpError::EmptyPoolVersion);
        }
        if req.board.pool_version.trim() != pv {
            return Err(AsyncPvpError::PoolVersionMismatch {
                expected: pv,
                got: req.board.pool_version,
            });
        }

        let mut conn = self.lock_conn()?;
        let cat = load_archived_catalog(&conn, &pv)?;
        let board = req.board.validate_for_range(&cat, MAX_ROUNDS, MAX_ROUNDS)?;

        let champion = self.get_or_init_champion_locked(&conn, &req.day_key, &pv, &cat)?;
        if champion.champion_id != req.champion_id {
            return Err(AsyncPvpError::ChampionMismatch {
                day_key: req.day_key,
                expected_id: champion.champion_id,
                got_id: req.champion_id,
            });
        }

        let verification = verify_crown_victory(&cat, &board, &champion.board)?;
        if !verification.won() {
            let existing = load_ranked_contenders(&conn, &req.day_key, &pv)?;
            let champion_beaten_today = !existing.is_empty();
            let top3 = if champion_beaten_today {
                existing.into_iter().take(3).collect()
            } else {
                Vec::new()
            };
            return Ok(CrownSubmitResponse {
                accepted: false,
                battle_outcome: verification.outcome,
                pairs_resolved: verification.pairs_resolved,
                player_hp_remaining: verification.player_hp_remaining,
                champion_hp_remaining: verification.champion_hp_remaining,
                day_key: req.day_key,
                pool_version: pv,
                champion_id: champion.champion_id,
                contender: None,
                champion_beaten_today,
                top3,
            });
        }

        let contender_id = self.next_id("cont");
        let now = self.now_unix();
        let board_json = serde_json::to_string(&board)
            .map_err(|e| AsyncPvpError::Storage(format!("serialize contender board: {e}")))?;

        let tx = conn
            .transaction()
            .map_err(|e| AsyncPvpError::Storage(format!("begin contender tx: {e}")))?;
        tx.execute(
            "INSERT INTO contenders (contender_id, day_key, pool_version, champion_id, player_tag, run_id, board_json, submitted_at_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                contender_id,
                req.day_key,
                pv,
                champion.champion_id,
                board.player_tag,
                req.run_id,
                board_json,
                now,
            ],
        )
        .map_err(|e| AsyncPvpError::Storage(format!("insert contender: {e}")))?;

        let inputs = load_contender_inputs(&tx, &req.day_key, &pv)?;
        let ranked = rank_contenders(&cat, &inputs)?;
        persist_contender_rankings(&tx, &ranked)?;
        tx.commit()
            .map_err(|e| AsyncPvpError::Storage(format!("commit contender tx: {e}")))?;

        let mine = ranked
            .iter()
            .find(|c| c.contender_id == contender_id)
            .cloned();
        let top3 = ranked.into_iter().take(3).collect();

        Ok(CrownSubmitResponse {
            accepted: true,
            battle_outcome: verification.outcome,
            pairs_resolved: verification.pairs_resolved,
            player_hp_remaining: verification.player_hp_remaining,
            champion_hp_remaining: verification.champion_hp_remaining,
            day_key: req.day_key,
            pool_version: pv,
            champion_id: champion.champion_id,
            contender: mine,
            champion_beaten_today: true,
            top3,
        })
    }

    /// Returns whether Today's Champion has been beaten today and, once beaten, the Top 3 Contenders.
    pub fn get_contenders(
        &self,
        day_key: Option<&str>,
        pool_version: Option<&str>,
    ) -> Result<ContendersResponse, AsyncPvpError> {
        let dk = match day_key {
            Some(k) => {
                parse_utc_day_key(k)?;
                k.to_string()
            }
            None => self.current_day_key(),
        };
        let pv = pool_version
            .map(str::to_string)
            .unwrap_or_else(|| self.active_pool_version());
        let conn = self.lock_conn()?;
        let cat = load_archived_catalog(&conn, &pv)?;
        let champion = self.get_or_init_champion_locked(&conn, &dk, &pv, &cat)?;
        let ranked = load_ranked_contenders(&conn, &dk, &pv)?;
        let total_contenders = ranked.len();
        let champion_beaten_today = total_contenders > 0;
        let top3 = if champion_beaten_today {
            ranked.into_iter().take(3).collect()
        } else {
            Vec::new()
        };

        Ok(ContendersResponse {
            day_key: dk,
            pool_version: pv,
            champion_id: champion.champion_id,
            champion_beaten_today,
            total_contenders,
            top3,
        })
    }

    /// Deterministic nightly rollover crowning `to_day_key` from `from_day_key`'s #1 contender
    /// (or carrying over if unbeaten). Idempotent if `to_day_key` already has a locked champion.
    pub fn coronate(&self, req: CoronationRequest) -> Result<CoronationResponse, AsyncPvpError> {
        parse_utc_day_key(&req.from_day_key)?;
        let to_day_key = match req.to_day_key {
            Some(k) => {
                parse_utc_day_key(&k)?;
                k
            }
            None => next_utc_day_key(&req.from_day_key)?,
        };
        let pv = req
            .pool_version
            .unwrap_or_else(|| self.active_pool_version());

        let mut conn = self.lock_conn()?;
        let cat = load_archived_catalog(&conn, &pv)?;
        if let Some(existing) = load_champion_by_day_pool(&conn, &to_day_key, &pv)? {
            let contenders_evaluated =
                count_contenders_for_day_pool(&conn, &req.from_day_key, &pv)?;
            return Ok(CoronationResponse {
                from_day_key: req.from_day_key,
                to_day_key,
                pool_version: pv,
                carried_over_champion: existing.reign_record.starts_with("Reign continued")
                    || existing.is_seeded_default,
                new_champion: existing,
                contenders_evaluated,
            });
        }

        let tx = conn
            .transaction()
            .map_err(|e| AsyncPvpError::Storage(format!("begin coronation tx: {e}")))?;

        let inputs = load_contender_inputs(&tx, &req.from_day_key, &pv)?;
        let contenders_evaluated = inputs.len();

        let (new_champion, carried_over_champion) = if !inputs.is_empty() {
            let ranked = rank_contenders(&cat, &inputs)?;
            persist_contender_rankings(&tx, &ranked)?;
            let winner = &ranked[0];
            let record = ChampionRecord {
                day_key: to_day_key.clone(),
                pool_version: pv.clone(),
                champion_id: format!("champ-{to_day_key}-{pv}-{}", winner.contender_id),
                player_tag: winner.player_tag.clone(),
                board: winner.board.clone(),
                crowned_at_unix: self.now_unix(),
                is_seeded_default: false,
                reign_record: format!(
                    "Crowned #1 from {} ({}W-{}L-{}D)",
                    req.from_day_key, winner.wins, winner.losses, winner.draws
                ),
            };
            (record, false)
        } else {
            let prior = match load_champion_by_day_pool(&tx, &req.from_day_key, &pv)? {
                Some(c) => c,
                None => seeded_daily_champion(&cat, &pv, &req.from_day_key, self.now_unix()),
            };
            let record = ChampionRecord {
                day_key: to_day_key.clone(),
                pool_version: pv.clone(),
                champion_id: format!("champ-{to_day_key}-{pv}-carry"),
                player_tag: prior.player_tag.clone(),
                board: prior.board.clone(),
                crowned_at_unix: self.now_unix(),
                is_seeded_default: prior.is_seeded_default,
                reign_record: format!("Reign continued from {} (unbeaten)", req.from_day_key),
            };
            (record, true)
        };

        insert_champion(&tx, &new_champion)?;
        tx.commit()
            .map_err(|e| AsyncPvpError::Storage(format!("commit coronation tx: {e}")))?;

        Ok(CoronationResponse {
            from_day_key: req.from_day_key,
            to_day_key,
            pool_version: pv,
            new_champion,
            contenders_evaluated,
            carried_over_champion,
        })
    }

    /// Ghost pool counts grouped by round (`1..=7`) for `pool_version` (default active).
    pub fn ghost_counts_by_round(
        &self,
        pool_version: Option<&str>,
    ) -> Result<Vec<(u32, usize, usize)>, AsyncPvpError> {
        let pv = pool_version
            .map(str::to_string)
            .unwrap_or_else(|| self.active_pool_version());
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT round,
                        SUM(CASE WHEN is_bot = 0 THEN 1 ELSE 0 END) AS player_cnt,
                        SUM(CASE WHEN is_bot = 1 THEN 1 ELSE 0 END) AS bot_cnt
                 FROM ghosts
                 WHERE pool_version = ?1
                 GROUP BY round
                 ORDER BY round ASC",
            )
            .map_err(|e| AsyncPvpError::Storage(format!("prepare ghost counts: {e}")))?;
        let rows = stmt
            .query_map(params![pv], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    row.get::<_, i64>(1)? as usize,
                    row.get::<_, i64>(2)? as usize,
                ))
            })
            .map_err(|e| AsyncPvpError::Storage(format!("query ghost counts: {e}")))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AsyncPvpError::Storage(format!("read ghost count: {e}")))?);
        }
        Ok(out)
    }

    fn get_or_init_champion_locked(
        &self,
        conn: &Connection,
        day_key: &str,
        pool_version: &str,
        catalog: &GridCatalog,
    ) -> Result<ChampionRecord, AsyncPvpError> {
        if let Some(existing) = load_champion_by_day_pool(conn, day_key, pool_version)? {
            return Ok(existing);
        }

        let prev = prev_utc_day_key(day_key)?;
        let prev_inputs = load_contender_inputs(conn, &prev, pool_version)?;
        let champ = if !prev_inputs.is_empty() {
            let ranked = rank_contenders(catalog, &prev_inputs)?;
            let winner = &ranked[0];
            ChampionRecord {
                day_key: day_key.to_string(),
                pool_version: pool_version.to_string(),
                champion_id: format!("champ-{day_key}-{pool_version}-{}", winner.contender_id),
                player_tag: winner.player_tag.clone(),
                board: winner.board.clone(),
                crowned_at_unix: self.now_unix(),
                is_seeded_default: false,
                reign_record: format!(
                    "Crowned #1 from {} ({}W-{}L-{}D)",
                    prev, winner.wins, winner.losses, winner.draws
                ),
            }
        } else if let Some(prior) = load_champion_by_day_pool(conn, &prev, pool_version)? {
            ChampionRecord {
                day_key: day_key.to_string(),
                pool_version: pool_version.to_string(),
                champion_id: format!("champ-{day_key}-{pool_version}-carry"),
                player_tag: prior.player_tag,
                board: prior.board,
                crowned_at_unix: self.now_unix(),
                is_seeded_default: prior.is_seeded_default,
                reign_record: format!("Reign continued from {prev} (unbeaten)"),
            }
        } else {
            seeded_daily_champion(catalog, pool_version, day_key, self.now_unix())
        };

        insert_champion(conn, &champ)?;
        Ok(champ)
    }
}

fn archive_catalog_immutable(
    conn: &Connection,
    pool_version: &str,
    catalog: &GridCatalog,
    now_unix: i64,
) -> Result<(), AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "INSERT OR IGNORE INTO card_archive (pool_version, card_id, definition_json, archived_at_unix)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare card_archive insert: {e}")))?;
    for card in &catalog.cards {
        let json = serde_json::to_string(card)
            .map_err(|e| AsyncPvpError::Storage(format!("serialize card '{}': {e}", card.id)))?;
        stmt.execute(params![pool_version, card.id, json, now_unix])
            .map_err(|e| AsyncPvpError::Storage(format!("insert card_archive '{}': {e}", card.id)))?;
    }
    Ok(())
}

fn load_archived_catalog(
    conn: &Connection,
    pool_version: &str,
) -> Result<GridCatalog, AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "SELECT definition_json FROM card_archive WHERE pool_version = ?1 ORDER BY card_id ASC",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare card_archive load: {e}")))?;
    let rows = stmt
        .query_map(params![pool_version], |row| row.get::<_, String>(0))
        .map_err(|e| AsyncPvpError::Storage(format!("query card_archive: {e}")))?;
    let mut cards = Vec::new();
    for item in rows {
        let json = item.map_err(|e| AsyncPvpError::Storage(format!("read card_archive row: {e}")))?;
        let def: GridCardDef = serde_json::from_str(&json)
            .map_err(|e| AsyncPvpError::Storage(format!("deserialize archived card: {e}")))?;
        cards.push(def);
    }
    if cards.is_empty() {
        return Err(AsyncPvpError::UnknownPoolVersion(pool_version.to_string()));
    }
    Ok(GridCatalog::from_cards(cards))
}

fn ensure_seeded_bots_for_pool(
    conn: &Connection,
    catalog: &GridCatalog,
    pool_version: &str,
    day_key: &str,
    now_unix: i64,
) -> Result<(), AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "INSERT OR IGNORE INTO ghosts
             (ghost_id, day_key, pool_version, round, card_count, is_bot, player_tag, run_id, board_json, created_at_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, NULL, ?7, ?8)",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare bot seed insert: {e}")))?;
    for round in 1..MAX_ROUNDS {
        for bot in seeded_archetype_ghosts(catalog, pool_version, round) {
            let json = serde_json::to_string(&bot.board)
                .map_err(|e| AsyncPvpError::Storage(format!("serialize bot board: {e}")))?;
            stmt.execute(params![
                bot.ghost_id,
                day_key,
                pool_version,
                round,
                bot.board.card_count() as i64,
                bot.player_tag,
                json,
                now_unix,
            ])
            .map_err(|e| AsyncPvpError::Storage(format!("insert bot ghost: {e}")))?;
        }
    }
    Ok(())
}

fn insert_champion(conn: &Connection, champ: &ChampionRecord) -> Result<(), AsyncPvpError> {
    let board_json = serde_json::to_string(&champ.board)
        .map_err(|e| AsyncPvpError::Storage(format!("serialize champion board: {e}")))?;
    conn.execute(
        "INSERT INTO daily_champions
         (day_key, pool_version, champion_id, player_tag, board_json, crowned_at_unix, is_seeded_default, reign_record)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            champ.day_key,
            champ.pool_version,
            champ.champion_id,
            champ.player_tag,
            board_json,
            champ.crowned_at_unix,
            i64::from(champ.is_seeded_default),
            champ.reign_record,
        ],
    )
    .map_err(|e| AsyncPvpError::Storage(format!("insert daily champion: {e}")))?;
    Ok(())
}

fn parse_champion_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(ChampionRecord, String)> {
    let day_key: String = row.get(0)?;
    let pool_version: String = row.get(1)?;
    let champion_id: String = row.get(2)?;
    let player_tag: String = row.get(3)?;
    let board_json: String = row.get(4)?;
    let crowned_at_unix: i64 = row.get(5)?;
    let is_seeded_default: i64 = row.get(6)?;
    let reign_record: String = row.get(7)?;
    Ok((
        ChampionRecord {
            day_key,
            pool_version: pool_version.clone(),
            champion_id,
            player_tag,
            board: GridBoardSnapshot {
                round: MAX_ROUNDS,
                pool_version,
                slots: Default::default(),
                player_tag: String::new(),
            },
            crowned_at_unix,
            is_seeded_default: is_seeded_default != 0,
            reign_record,
        },
        board_json,
    ))
}

fn load_champion_by_day_pool(
    conn: &Connection,
    day_key: &str,
    pool_version: &str,
) -> Result<Option<ChampionRecord>, AsyncPvpError> {
    let row = conn
        .query_row(
            "SELECT day_key, pool_version, champion_id, player_tag, board_json, crowned_at_unix, is_seeded_default, reign_record
             FROM daily_champions WHERE day_key = ?1 AND pool_version = ?2",
            params![day_key, pool_version],
            parse_champion_row,
        )
        .optional()
        .map_err(|e| AsyncPvpError::Storage(format!("load daily champion: {e}")))?;
    let Some((mut champ, board_json)) = row else {
        return Ok(None);
    };
    champ.board = serde_json::from_str(&board_json)
        .map_err(|e| AsyncPvpError::Storage(format!("deserialize champion board: {e}")))?;
    Ok(Some(champ))
}

fn load_champion_by_id(
    conn: &Connection,
    champion_id: &str,
) -> Result<Option<ChampionRecord>, AsyncPvpError> {
    let row = conn
        .query_row(
            "SELECT day_key, pool_version, champion_id, player_tag, board_json, crowned_at_unix, is_seeded_default, reign_record
             FROM daily_champions WHERE champion_id = ?1",
            params![champion_id],
            parse_champion_row,
        )
        .optional()
        .map_err(|e| AsyncPvpError::Storage(format!("load champion by id: {e}")))?;
    let Some((mut champ, board_json)) = row else {
        return Ok(None);
    };
    champ.board = serde_json::from_str(&board_json)
        .map_err(|e| AsyncPvpError::Storage(format!("deserialize champion board: {e}")))?;
    Ok(Some(champ))
}

fn count_contenders_for_day_pool(
    conn: &Connection,
    day_key: &str,
    pool_version: &str,
) -> Result<usize, AsyncPvpError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM contenders WHERE day_key = ?1 AND pool_version = ?2",
            params![day_key, pool_version],
            |r| r.get(0),
        )
        .map_err(|e| AsyncPvpError::Storage(format!("count contenders: {e}")))?;
    Ok(count.max(0) as usize)
}

fn load_contender_inputs(
    conn: &Connection,
    day_key: &str,
    pool_version: &str,
) -> Result<Vec<ContenderInput>, AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "SELECT contender_id, day_key, pool_version, player_tag, board_json, submitted_at_unix
             FROM contenders WHERE day_key = ?1 AND pool_version = ?2
             ORDER BY submitted_at_unix ASC, contender_id ASC",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare contender inputs: {e}")))?;
    let rows = stmt
        .query_map(params![day_key, pool_version], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .map_err(|e| AsyncPvpError::Storage(format!("query contender inputs: {e}")))?;

    let mut out = Vec::new();
    for item in rows {
        let (contender_id, dk, pv, player_tag, board_json, submitted_at_unix) =
            item.map_err(|e| AsyncPvpError::Storage(format!("read contender input: {e}")))?;
        let board: GridBoardSnapshot = serde_json::from_str(&board_json)
            .map_err(|e| AsyncPvpError::Storage(format!("deserialize contender board: {e}")))?;
        out.push(ContenderInput {
            contender_id,
            day_key: dk,
            pool_version: pv,
            player_tag,
            board,
            submitted_at_unix,
        });
    }
    Ok(out)
}

fn persist_contender_rankings(
    conn: &Connection,
    ranked: &[ContenderRecord],
) -> Result<(), AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "UPDATE contenders
             SET wins = ?1, losses = ?2, draws = ?3, matches_played = ?4, win_rate_bps = ?5, rank = ?6
             WHERE contender_id = ?7",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare contender update: {e}")))?;
    for c in ranked {
        stmt.execute(params![
            c.wins,
            c.losses,
            c.draws,
            c.matches_played,
            c.win_rate_bps,
            c.rank as i64,
            c.contender_id,
        ])
        .map_err(|e| AsyncPvpError::Storage(format!("update contender rank: {e}")))?;
    }
    Ok(())
}

fn load_ranked_contenders(
    conn: &Connection,
    day_key: &str,
    pool_version: &str,
) -> Result<Vec<ContenderRecord>, AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "SELECT contender_id, day_key, pool_version, rank, player_tag, board_json,
                    wins, losses, draws, matches_played, win_rate_bps, submitted_at_unix
             FROM contenders
             WHERE day_key = ?1 AND pool_version = ?2
             ORDER BY rank ASC, submitted_at_unix ASC, contender_id ASC",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare ranked contenders: {e}")))?;
    let rows = stmt
        .query_map(params![day_key, pool_version], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)? as usize,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, u32>(6)?,
                row.get::<_, u32>(7)?,
                row.get::<_, u32>(8)?,
                row.get::<_, u32>(9)?,
                row.get::<_, u32>(10)?,
                row.get::<_, i64>(11)?,
            ))
        })
        .map_err(|e| AsyncPvpError::Storage(format!("query ranked contenders: {e}")))?;

    let mut out = Vec::new();
    for item in rows {
        let (
            contender_id,
            dk,
            pv,
            rank,
            player_tag,
            board_json,
            wins,
            losses,
            draws,
            matches_played,
            win_rate_bps,
            submitted_at_unix,
        ) = item.map_err(|e| AsyncPvpError::Storage(format!("read ranked contender: {e}")))?;
        let board: GridBoardSnapshot = serde_json::from_str(&board_json)
            .map_err(|e| AsyncPvpError::Storage(format!("deserialize ranked contender board: {e}")))?;
        out.push(ContenderRecord {
            contender_id,
            day_key: dk,
            pool_version: pv,
            rank,
            player_tag,
            board,
            wins,
            losses,
            draws,
            matches_played,
            win_rate_bps,
            submitted_at_unix,
        });
    }
    Ok(out)
}
