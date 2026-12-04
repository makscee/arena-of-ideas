//! SQLite persistence and core Async PvP service (`AsyncPvpService`).
//!
//! Manages:
//! - Same-round blind ghost storage & matchmaking (Rounds 1–11) with seeded fallback
//! - Locked 24h Daily Champion per UTC day (inspectable from Round 1, pinned per run)
//! - Round 12 Crown Fight deterministic verification + round-robin Contender Pool
//! - Live Top-3 Contenders visibility gate (hidden before first Champion defeat, visible after)
//! - Deterministic nightly coronation rollover (`coronate`)

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension, params};

use crate::battle::PureConfig;
use crate::run::{CardCatalog, MAX_ROUNDS, tier_budget};

use super::protocol::{
    AsyncPvpError, ChampionRecord, ChampionResponse, ContenderRecord, ContendersResponse,
    CoronationRequest, CoronationResponse, CrownSubmitRequest, CrownSubmitResponse,
    FetchGhostResponse, GhostRecord, GhostSource, HealthResponse, PlayerBoardSnapshot,
    SubmitGhostRequest, SubmitGhostResponse, next_utc_day_key, now_unix_secs, parse_utc_day_key,
    prev_utc_day_key, utc_day_key_from_unix,
};
use super::scoring::{ContenderInput, rank_contenders, verify_crown_victory};
use super::seed::{seeded_daily_champion, seeded_ghost_for_round};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS daily_champions (
    day_key TEXT PRIMARY KEY,
    champion_id TEXT NOT NULL UNIQUE,
    player_tag TEXT NOT NULL,
    board_json TEXT NOT NULL,
    crowned_at_unix INTEGER NOT NULL,
    is_seeded_default INTEGER NOT NULL,
    reign_record TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ghosts (
    ghost_id TEXT PRIMARY KEY,
    day_key TEXT NOT NULL,
    round INTEGER NOT NULL,
    tier_budget_sum INTEGER NOT NULL,
    player_tag TEXT NOT NULL,
    run_id TEXT,
    board_json TEXT NOT NULL,
    created_at_unix INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ghosts_round_budget
    ON ghosts (round, tier_budget_sum, created_at_unix);

CREATE TABLE IF NOT EXISTS contenders (
    contender_id TEXT PRIMARY KEY,
    day_key TEXT NOT NULL,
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

CREATE INDEX IF NOT EXISTS idx_contenders_day_rank
    ON contenders (day_key, rank);
"#;

pub type ClockFn = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Thread-safe SQLite-backed Async PvP service shared by the HTTP server and CLI tools.
pub struct AsyncPvpService {
    conn: Mutex<Connection>,
    catalog: CardCatalog,
    config: PureConfig,
    clock: ClockFn,
    fixed_day_override: Option<String>,
    id_seq: AtomicU64,
}

impl AsyncPvpService {
    /// Opens (or creates) a file-backed SQLite database (or `":memory:"`).
    pub fn open(path: impl AsRef<Path>, catalog: CardCatalog) -> Result<Self, AsyncPvpError> {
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

        Ok(Self {
            conn: Mutex::new(conn),
            catalog,
            config: PureConfig::default(),
            clock: Arc::new(now_unix_secs),
            fixed_day_override: None,
            id_seq: AtomicU64::new(1),
        })
    }

    pub fn open_in_memory(catalog: CardCatalog) -> Result<Self, AsyncPvpError> {
        Self::open(":memory:", catalog)
    }

    pub fn with_config(mut self, config: PureConfig) -> Self {
        self.config = config;
        self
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

    pub fn catalog(&self) -> &CardCatalog {
        &self.catalog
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
        let conn = self.lock_conn()?;
        let champion = self.get_or_init_champion_locked(&conn, &day_key)?;
        Ok(HealthResponse {
            status: "ok".to_string(),
            day_key,
            catalog_cards: self.catalog.cards.len(),
            champion_id: champion.champion_id,
        })
    }

    /// Returns a locked 24h Daily Champion.
    /// - If `champion_id` is supplied, looks up that exact pinned champion (even from an earlier day).
    /// - Else if `day_key` is supplied, returns/locks that UTC day's champion.
    /// - Else returns/locks today's UTC Daily Champion.
    pub fn get_champion(
        &self,
        day_key: Option<&str>,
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
            self.get_or_init_champion_locked(&conn, &dk)?
        };

        let contender_count = count_contenders_for_day(&conn, &champion.day_key)?;
        Ok(ChampionResponse {
            champion,
            champion_beaten_today: contender_count > 0,
            contender_count,
        })
    }

    /// Stores a validated Round 1–11 board snapshot into the blind same-round ghost pool.
    pub fn submit_ghost(
        &self,
        req: SubmitGhostRequest,
    ) -> Result<SubmitGhostResponse, AsyncPvpError> {
        let board = req
            .board
            .validate_for_range(&self.catalog, 1, MAX_ROUNDS - 1)?;
        let day_key = self.current_day_key();
        let ghost_id = self.next_id("ghost");
        let now = self.now_unix();
        let board_json = serde_json::to_string(&board)
            .map_err(|e| AsyncPvpError::Storage(format!("serialize ghost board: {e}")))?;

        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO ghosts (ghost_id, day_key, round, tier_budget_sum, player_tag, run_id, board_json, created_at_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                ghost_id,
                day_key,
                board.round,
                board.tier_budget_sum,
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
            tier_budget_sum: board.tier_budget_sum,
            stored: true,
        })
    }

    /// Fetches a blind same-round ghost matching `round` (`1..=11`) and closest `Tier Budget`
    /// from SQLite, transparently falling back to deterministic seeded ghosts when sparse.
    pub fn fetch_ghost(
        &self,
        round: u32,
        target_budget: Option<u32>,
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
        let wanted_budget = target_budget.unwrap_or_else(|| tier_budget(round));
        let conn = self.lock_conn()?;

        let mut stmt = conn
            .prepare(
                "SELECT ghost_id, player_tag, run_id, tier_budget_sum, board_json
                 FROM ghosts
                 WHERE round = ?1
                 ORDER BY created_at_unix DESC, ghost_id ASC",
            )
            .map_err(|e| AsyncPvpError::Storage(format!("prepare ghost query: {e}")))?;

        let rows = stmt
            .query_map(params![round], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, u32>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| AsyncPvpError::Storage(format!("query ghosts: {e}")))?;

        let mut all_rows = Vec::new();
        for item in rows {
            all_rows
                .push(item.map_err(|e| AsyncPvpError::Storage(format!("read ghost row: {e}")))?);
        }
        let pool_size = all_rows.len();

        // Filter out the caller's own run (always) and own player tag (when requested).
        let candidates: Vec<_> = all_rows
            .into_iter()
            .filter(|(_, ptag, rid, _, _)| {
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

        if candidates.is_empty() {
            let ghost = seeded_ghost_for_round(&self.catalog, round, seed);
            return Ok(FetchGhostResponse { ghost, pool_size });
        }

        // Match closest Tier Budget first, then pick deterministically by `seed`.
        let min_diff = candidates
            .iter()
            .map(|(_, _, _, b, _)| b.abs_diff(wanted_budget))
            .min()
            .unwrap_or(0);
        let best: Vec<_> = candidates
            .into_iter()
            .filter(|(_, _, _, b, _)| b.abs_diff(wanted_budget) == min_diff)
            .collect();
        let pick = &best[(seed as usize) % best.len()];
        let board: PlayerBoardSnapshot = serde_json::from_str(&pick.4)
            .map_err(|e| AsyncPvpError::Storage(format!("deserialize ghost board: {e}")))?;

        Ok(FetchGhostResponse {
            ghost: GhostRecord {
                ghost_id: pick.0.clone(),
                round,
                player_tag: pick.1.clone(),
                board,
                source: GhostSource::PlayerPool,
            },
            pool_size,
        })
    }

    /// Verifies a Round 12 Crown Fight board against the run's pinned Daily Champion using
    /// Slice 3's deterministic battle engine. On victory, enters the board into that day's
    /// Contender Pool and immediately recomputes pairwise round-robin standings.
    pub fn submit_crown(
        &self,
        req: CrownSubmitRequest,
    ) -> Result<CrownSubmitResponse, AsyncPvpError> {
        parse_utc_day_key(&req.day_key)?;
        let board = req
            .board
            .validate_for_range(&self.catalog, MAX_ROUNDS, MAX_ROUNDS)?;

        let mut conn = self.lock_conn()?;
        let champion = self.get_or_init_champion_locked(&conn, &req.day_key)?;
        if champion.champion_id != req.champion_id {
            return Err(AsyncPvpError::ChampionMismatch {
                day_key: req.day_key,
                expected_id: champion.champion_id,
                got_id: req.champion_id,
            });
        }

        let verification =
            verify_crown_victory(&self.catalog, self.config, &board, &champion.board)?;

        if !verification.won() {
            let existing = load_ranked_contenders(&conn, &req.day_key)?;
            let champion_beaten_today = !existing.is_empty();
            let top3 = if champion_beaten_today {
                existing.into_iter().take(3).collect()
            } else {
                Vec::new()
            };
            return Ok(CrownSubmitResponse {
                accepted: false,
                battle_outcome: verification.outcome,
                battle_rounds: verification.battle_rounds,
                player_hp_remaining: verification.player_hp_remaining,
                champion_hp_remaining: verification.champion_hp_remaining,
                day_key: req.day_key,
                champion_id: champion.champion_id,
                contender: None,
                champion_beaten_today,
                top3,
            });
        }

        // Victory verified: insert contender and recompute round-robin standings atomically.
        let contender_id = self.next_id("cont");
        let now = self.now_unix();
        let board_json = serde_json::to_string(&board)
            .map_err(|e| AsyncPvpError::Storage(format!("serialize contender board: {e}")))?;

        let tx = conn
            .transaction()
            .map_err(|e| AsyncPvpError::Storage(format!("begin contender tx: {e}")))?;
        tx.execute(
            "INSERT INTO contenders (contender_id, day_key, champion_id, player_tag, run_id, board_json, submitted_at_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                contender_id,
                req.day_key,
                champion.champion_id,
                board.player_tag,
                req.run_id,
                board_json,
                now,
            ],
        )
        .map_err(|e| AsyncPvpError::Storage(format!("insert contender: {e}")))?;

        let inputs = load_contender_inputs(&tx, &req.day_key)?;
        let ranked = rank_contenders(&self.catalog, self.config, &inputs)?;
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
            battle_rounds: verification.battle_rounds,
            player_hp_remaining: verification.player_hp_remaining,
            champion_hp_remaining: verification.champion_hp_remaining,
            day_key: req.day_key,
            champion_id: champion.champion_id,
            contender: mine,
            champion_beaten_today: true,
            top3,
        })
    }

    /// Returns whether Today's Champion has been beaten today and, once beaten, exposes the live
    /// Top 3 Contenders with their full inspectable boards and win records.
    pub fn get_contenders(
        &self,
        day_key: Option<&str>,
    ) -> Result<ContendersResponse, AsyncPvpError> {
        let dk = match day_key {
            Some(k) => {
                parse_utc_day_key(k)?;
                k.to_string()
            }
            None => self.current_day_key(),
        };
        let conn = self.lock_conn()?;
        let champion = self.get_or_init_champion_locked(&conn, &dk)?;
        let ranked = load_ranked_contenders(&conn, &dk)?;
        let total_contenders = ranked.len();
        let champion_beaten_today = total_contenders > 0;
        let top3 = if champion_beaten_today {
            ranked.into_iter().take(3).collect()
        } else {
            Vec::new()
        };

        Ok(ContendersResponse {
            day_key: dk,
            champion_id: champion.champion_id,
            champion_beaten_today,
            total_contenders,
            top3,
        })
    }

    /// Deterministic nightly rollover: crowns `to_day_key` (default: `from_day_key + 1 day`)
    /// from `from_day_key`'s #1 contender (or carries over `from_day_key`'s champion if unbeaten).
    /// Idempotent: if `to_day_key` already has a locked champion, returns it unchanged.
    pub fn coronate(&self, req: CoronationRequest) -> Result<CoronationResponse, AsyncPvpError> {
        parse_utc_day_key(&req.from_day_key)?;
        let to_day_key = match req.to_day_key {
            Some(k) => {
                parse_utc_day_key(&k)?;
                k
            }
            None => next_utc_day_key(&req.from_day_key)?,
        };

        let mut conn = self.lock_conn()?;
        if let Some(existing) = load_champion_by_day(&conn, &to_day_key)? {
            let contenders_evaluated = count_contenders_for_day(&conn, &req.from_day_key)?;
            return Ok(CoronationResponse {
                from_day_key: req.from_day_key,
                to_day_key,
                carried_over_champion: existing.reign_record.starts_with("Reign continued")
                    || existing.is_seeded_default,
                new_champion: existing,
                contenders_evaluated,
            });
        }

        let tx = conn
            .transaction()
            .map_err(|e| AsyncPvpError::Storage(format!("begin coronation tx: {e}")))?;

        let inputs = load_contender_inputs(&tx, &req.from_day_key)?;
        let contenders_evaluated = inputs.len();

        let (new_champion, carried_over_champion) = if !inputs.is_empty() {
            let ranked = rank_contenders(&self.catalog, self.config, &inputs)?;
            persist_contender_rankings(&tx, &ranked)?;
            let winner = &ranked[0];
            let record = ChampionRecord {
                day_key: to_day_key.clone(),
                champion_id: format!("champ-{to_day_key}-{}", winner.contender_id),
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
            let prior = match load_champion_by_day(&tx, &req.from_day_key)? {
                Some(c) => c,
                None => seeded_daily_champion(&self.catalog, &req.from_day_key, self.now_unix()),
            };
            let record = ChampionRecord {
                day_key: to_day_key.clone(),
                champion_id: format!("champ-{to_day_key}-carry"),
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
            new_champion,
            contenders_evaluated,
            carried_over_champion,
        })
    }

    /// Ghost pool counts grouped by round (`1..=11`) for diagnostics / `arena_server status`.
    pub fn ghost_counts_by_round(&self) -> Result<Vec<(u32, usize)>, AsyncPvpError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT round, COUNT(*) FROM ghosts GROUP BY round ORDER BY round ASC")
            .map_err(|e| AsyncPvpError::Storage(format!("prepare ghost counts: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, u32>(0)?, row.get::<_, i64>(1)? as usize))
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
    ) -> Result<ChampionRecord, AsyncPvpError> {
        if let Some(existing) = load_champion_by_day(conn, day_key)? {
            return Ok(existing);
        }

        // Automatic rollover if yesterday has contenders or an existing champion.
        let prev = prev_utc_day_key(day_key)?;
        let prev_inputs = load_contender_inputs(conn, &prev)?;
        let champ = if !prev_inputs.is_empty() {
            let ranked = rank_contenders(&self.catalog, self.config, &prev_inputs)?;
            let winner = &ranked[0];
            ChampionRecord {
                day_key: day_key.to_string(),
                champion_id: format!("champ-{day_key}-{}", winner.contender_id),
                player_tag: winner.player_tag.clone(),
                board: winner.board.clone(),
                crowned_at_unix: self.now_unix(),
                is_seeded_default: false,
                reign_record: format!(
                    "Crowned #1 from {} ({}W-{}L-{}D)",
                    prev, winner.wins, winner.losses, winner.draws
                ),
            }
        } else if let Some(prior) = load_champion_by_day(conn, &prev)? {
            ChampionRecord {
                day_key: day_key.to_string(),
                champion_id: format!("champ-{day_key}-carry"),
                player_tag: prior.player_tag,
                board: prior.board,
                crowned_at_unix: self.now_unix(),
                is_seeded_default: prior.is_seeded_default,
                reign_record: format!("Reign continued from {prev} (unbeaten)"),
            }
        } else {
            seeded_daily_champion(&self.catalog, day_key, self.now_unix())
        };

        insert_champion(conn, &champ)?;
        Ok(champ)
    }
}

fn insert_champion(conn: &Connection, champ: &ChampionRecord) -> Result<(), AsyncPvpError> {
    let board_json = serde_json::to_string(&champ.board)
        .map_err(|e| AsyncPvpError::Storage(format!("serialize champion board: {e}")))?;
    conn.execute(
        "INSERT INTO daily_champions
         (day_key, champion_id, player_tag, board_json, crowned_at_unix, is_seeded_default, reign_record)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            champ.day_key,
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
    let champion_id: String = row.get(1)?;
    let player_tag: String = row.get(2)?;
    let board_json: String = row.get(3)?;
    let crowned_at_unix: i64 = row.get(4)?;
    let is_seeded_default: i64 = row.get(5)?;
    let reign_record: String = row.get(6)?;
    Ok((
        ChampionRecord {
            day_key,
            champion_id,
            player_tag,
            board: PlayerBoardSnapshot {
                round: MAX_ROUNDS,
                lanes: Default::default(),
                tier_budget_sum: 0,
                player_tag: String::new(),
            },
            crowned_at_unix,
            is_seeded_default: is_seeded_default != 0,
            reign_record,
        },
        board_json,
    ))
}

fn load_champion_by_day(
    conn: &Connection,
    day_key: &str,
) -> Result<Option<ChampionRecord>, AsyncPvpError> {
    let row = conn
        .query_row(
            "SELECT day_key, champion_id, player_tag, board_json, crowned_at_unix, is_seeded_default, reign_record
             FROM daily_champions WHERE day_key = ?1",
            params![day_key],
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
            "SELECT day_key, champion_id, player_tag, board_json, crowned_at_unix, is_seeded_default, reign_record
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

fn count_contenders_for_day(conn: &Connection, day_key: &str) -> Result<usize, AsyncPvpError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM contenders WHERE day_key = ?1",
            params![day_key],
            |r| r.get(0),
        )
        .map_err(|e| AsyncPvpError::Storage(format!("count contenders: {e}")))?;
    Ok(count.max(0) as usize)
}

fn load_contender_inputs(
    conn: &Connection,
    day_key: &str,
) -> Result<Vec<ContenderInput>, AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "SELECT contender_id, day_key, player_tag, board_json, submitted_at_unix
             FROM contenders WHERE day_key = ?1
             ORDER BY submitted_at_unix ASC, contender_id ASC",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare contender inputs: {e}")))?;
    let rows = stmt
        .query_map(params![day_key], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .map_err(|e| AsyncPvpError::Storage(format!("query contender inputs: {e}")))?;

    let mut out = Vec::new();
    for item in rows {
        let (contender_id, dk, player_tag, board_json, submitted_at_unix) =
            item.map_err(|e| AsyncPvpError::Storage(format!("read contender input: {e}")))?;
        let board: PlayerBoardSnapshot = serde_json::from_str(&board_json)
            .map_err(|e| AsyncPvpError::Storage(format!("deserialize contender board: {e}")))?;
        out.push(ContenderInput {
            contender_id,
            day_key: dk,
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
) -> Result<Vec<ContenderRecord>, AsyncPvpError> {
    let mut stmt = conn
        .prepare(
            "SELECT contender_id, day_key, rank, player_tag, board_json,
                    wins, losses, draws, matches_played, win_rate_bps, submitted_at_unix
             FROM contenders
             WHERE day_key = ?1
             ORDER BY rank ASC, submitted_at_unix ASC, contender_id ASC",
        )
        .map_err(|e| AsyncPvpError::Storage(format!("prepare ranked contenders: {e}")))?;
    let rows = stmt
        .query_map(params![day_key], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)? as usize,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, u32>(5)?,
                row.get::<_, u32>(6)?,
                row.get::<_, u32>(7)?,
                row.get::<_, u32>(8)?,
                row.get::<_, u32>(9)?,
                row.get::<_, i64>(10)?,
            ))
        })
        .map_err(|e| AsyncPvpError::Storage(format!("query ranked contenders: {e}")))?;

    let mut out = Vec::new();
    for item in rows {
        let (
            contender_id,
            dk,
            rank,
            player_tag,
            board_json,
            wins,
            losses,
            draws,
            matches_played,
            win_rate_bps,
            submitted_at_unix,
        ) = item.map_err(|e| AsyncPvpError::Storage(format!("read contender row: {e}")))?;
        let board: PlayerBoardSnapshot = serde_json::from_str(&board_json)
            .map_err(|e| AsyncPvpError::Storage(format!("deserialize contender board: {e}")))?;
        out.push(ContenderRecord {
            contender_id,
            day_key: dk,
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
