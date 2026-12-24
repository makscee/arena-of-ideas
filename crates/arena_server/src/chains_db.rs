//! SQLite persistence for Ability Chains runs, no-Ghost 10-floor Tower, Recent Tower Activity,
//! and deterministic battle replays (`makscee/games#153`, `#154`, `#161`).
use crate::db::{
    ABILITY_CHAINS_SCHEMA_KIND, ActivityItem, Db, DbError, PlayerInfo, now_unix, pick_challenger,
    random_short_id, random_token,
};
use arena_core::{
    chains::{
        combat::simulate_chains,
        fusion::ChainUnit,
        roster::{ChainRoster, production_roster, walk_fixture_roster},
        shop::{ChainEconomy, ChainShopAction},
        tower::{
            ChainBattleRecord, ChainFight, ChainRun, ChainTowerSeed, FLOOR_BOSS_MIN,
            validate_chain_team,
        },
    },
    run::ResultKind,
};
use rand::{RngCore, rngs::OsRng};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn roster_for_run(walk_fixture: bool) -> &'static ChainRoster {
    if walk_fixture {
        walk_fixture_roster()
    } else {
        production_roster()
    }
}

const MAX_CHAIN_CHALLENGERS_PER_FLOOR: i64 = 40;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainCrownInfo {
    pub floor: u32,
    pub owner_name: String,
    pub is_bot: bool,
    pub defenses: u32,
    pub claimed_at: Option<i64>,
    pub team: Vec<ChainUnit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainTowerSummary {
    pub height: u32,
    pub crown: ChainCrownInfo,
    pub activity: Vec<ActivityItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainLastFightInfo {
    pub kind: ChainFight,
    pub outcome: ResultKind,
    pub floor: u32,
    pub battle_id: String,
    pub opponent_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainRunSnapshot {
    pub id: String,
    pub revision: u64,
    pub over: bool,
    pub run: ChainRun,
    pub tower_height: u32,
    pub has_boss: bool,
    pub pending_battle: Option<ChainBattleRecord>,
    pub last_fight: Option<ChainLastFightInfo>,
}

impl Db {
    pub(crate) fn init_chains(&mut self, seed: Option<&ChainTowerSeed>) -> Result<(), DbError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS chain_tower_floors (
               floor INTEGER PRIMARY KEY,
               boss_team_json TEXT,
               boss_player_id TEXT REFERENCES players(id),
               boss_username TEXT,
               boss_is_bot INTEGER NOT NULL DEFAULT 0,
               boss_claimed_at INTEGER,
               boss_defenses INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS chain_tower_challengers (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               floor INTEGER NOT NULL,
               player_id TEXT REFERENCES players(id),
               username TEXT NOT NULL,
               is_bot INTEGER NOT NULL DEFAULT 0,
               team_json TEXT NOT NULL,
               created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_chain_challengers_floor
               ON chain_tower_challengers(floor, id DESC);

             CREATE TABLE IF NOT EXISTS chain_battles (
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
               causal_trace_json TEXT NOT NULL,
               created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS chain_tower_activity (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               kind TEXT NOT NULL,
               floor INTEGER NOT NULL,
               winner_id TEXT REFERENCES players(id),
               winner_name TEXT NOT NULL,
               loser_name TEXT,
               battle_id TEXT REFERENCES chain_battles(id),
               created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS chain_runs (
               id TEXT PRIMARY KEY,
               player_id TEXT NOT NULL REFERENCES players(id) ON DELETE CASCADE,
               status TEXT NOT NULL,
               revision INTEGER NOT NULL DEFAULT 1,
               state_json TEXT NOT NULL,
               pending_battle_id TEXT REFERENCES chain_battles(id),
               last_fight_json TEXT,
               created_at INTEGER NOT NULL,
               updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_chain_runs_player
               ON chain_runs(player_id, status, updated_at DESC);",
        )?;
        self.seed_chain_tower_if_empty(seed)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO arena_meta (key, value) VALUES ('schema_kind', ?1)",
            params![ABILITY_CHAINS_SCHEMA_KIND],
        )?;
        Ok(())
    }

    fn seed_chain_tower_if_empty(&mut self, custom_seed: Option<&ChainTowerSeed>) -> Result<(), DbError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM chain_tower_floors", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }
        let owned_default;
        let seed = match custom_seed {
            Some(s) => {
                s.validate_launch_10().map_err(DbError::BadRequest)?;
                s
            }
            None => {
                owned_default = ChainTowerSeed::default_bot_seeded_10(production_roster());
                &owned_default
            }
        };

        let now = now_unix();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut bot_ids: HashMap<String, String> = HashMap::new();

        let ensure_bot = |tx: &rusqlite::Transaction<'_>,
                          bot_ids: &mut HashMap<String, String>,
                          name: &str|
         -> Result<String, DbError> {
            let lower = name.to_lowercase();
            if let Some(existing) = bot_ids.get(&lower) {
                return Ok(existing.clone());
            }
            let id = format!("cbot_{}", bot_ids.len());
            tx.execute(
                "INSERT OR IGNORE INTO players (id, username, username_lower, is_bot, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 1, ?4, ?4)",
                params![id, name, lower, now],
            )?;
            let actual_id: String = tx.query_row(
                "SELECT id FROM players WHERE username_lower = ?1",
                params![lower],
                |r| r.get(0),
            )?;
            bot_ids.insert(lower, actual_id.clone());
            Ok(actual_id)
        };

        let mut summit_bot: Option<(u32, String, String)> = None;
        for floor in &seed.floors {
            let floor_num = floor.floor;
            if floor_num < FLOOR_BOSS_MIN {
                // Floors 1–2: climb-only, NO boss, seeded with legal bot challengers (no Ghosts!).
                tx.execute(
                    "INSERT INTO chain_tower_floors
                     (floor, boss_team_json, boss_player_id, boss_username, boss_is_bot, boss_claimed_at, boss_defenses)
                     VALUES (?1, NULL, NULL, NULL, 1, NULL, 0)",
                    params![floor_num],
                )?;
            } else {
                let boss = floor
                    .boss
                    .as_ref()
                    .ok_or_else(|| DbError::BadRequest(format!("floor {floor_num} missing boss")))?;
                let boss_id = ensure_bot(&tx, &mut bot_ids, &boss.bot_name)?;
                let boss_json = serde_json::to_string(&boss.team)?;
                tx.execute(
                    "INSERT INTO chain_tower_floors
                     (floor, boss_team_json, boss_player_id, boss_username, boss_is_bot, boss_claimed_at, boss_defenses)
                     VALUES (?1, ?2, ?3, ?4, 1, ?5, 0)",
                    params![floor_num, boss_json, boss_id, boss.bot_name, now],
                )?;
                summit_bot = Some((floor_num, boss_id, boss.bot_name.clone()));
            }
            for entry in &floor.challengers {
                let bot_id = ensure_bot(&tx, &mut bot_ids, &entry.bot_name)?;
                let team_json = serde_json::to_string(&entry.team)?;
                tx.execute(
                    "INSERT INTO chain_tower_challengers (floor, player_id, username, is_bot, team_json, created_at)
                     VALUES (?1, ?2, ?3, 1, ?4, ?5)",
                    params![floor_num, bot_id, entry.bot_name, team_json, now],
                )?;
            }
        }

        if let Some((top_floor, champ_id, champ_name)) = summit_bot {
            tx.execute(
                "INSERT INTO chain_tower_activity (kind, floor, winner_id, winner_name, loser_name, battle_id, created_at)
                 VALUES ('champion', ?1, ?2, ?3, NULL, NULL, ?4)",
                params![top_floor, champ_id, champ_name, now],
            )?;
        }

        tx.execute(
            "INSERT OR REPLACE INTO arena_meta (key, value) VALUES ('seed_source', ?1)",
            params![seed.source],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO arena_meta (key, value) VALUES ('seeded_at', ?1)",
            params![now.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn chain_tower_height(&self) -> Result<u32, DbError> {
        let h: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(floor), 10) FROM chain_tower_floors",
            [],
            |r| r.get(0),
        )?;
        Ok(h.max(1) as u32)
    }

    pub fn chain_floor_has_boss(&self, floor: u32) -> Result<bool, DbError> {
        if floor < FLOOR_BOSS_MIN {
            return Ok(false);
        }
        let has: Option<bool> = self
            .conn
            .query_row(
                "SELECT boss_team_json IS NOT NULL FROM chain_tower_floors WHERE floor = ?1",
                params![floor],
                |r| r.get::<_, i64>(0).map(|v| v != 0),
            )
            .optional()?;
        Ok(has.unwrap_or(false))
    }

    pub fn chain_tower_summary(&self) -> Result<ChainTowerSummary, DbError> {
        let height = self.chain_tower_height()?;
        struct CrownRow {
            team_json: Option<String>,
            owner: Option<String>,
            is_bot: i64,
            claimed_at: Option<i64>,
            defenses: i64,
        }
        let row = self.conn.query_row(
            "SELECT boss_team_json, boss_username, boss_is_bot, boss_claimed_at, boss_defenses
             FROM chain_tower_floors WHERE floor = ?1",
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
        )?;
        let team: Vec<ChainUnit> = match row.team_json {
            Some(ref json) => serde_json::from_str(json)?,
            None => Vec::new(),
        };

        let mut stmt = self.conn.prepare(
            "SELECT id, kind, floor, winner_name, loser_name, battle_id, created_at
             FROM chain_tower_activity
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

        Ok(ChainTowerSummary {
            height,
            crown: ChainCrownInfo {
                floor: height,
                owner_name: row.owner.unwrap_or_else(|| "Champion".into()),
                is_bot: row.is_bot != 0,
                defenses: row.defenses.max(0) as u32,
                claimed_at: row.claimed_at,
                team,
            },
            activity,
        })
    }

    pub fn get_chain_battle(&self, id: &str) -> Result<Option<ChainBattleRecord>, DbError> {
        struct BattleRow {
            id: String,
            floor: i64,
            fight_kind: String,
            left_name: String,
            right_name: String,
            left_json: String,
            right_json: String,
            seed: i64,
            outcome: String,
            turns: i64,
            trace_json: String,
            created_at: i64,
        }
        let row = self
            .conn
            .query_row(
                "SELECT id, floor, fight_kind, left_name, right_name, left_team_json, right_team_json,
                        seed, outcome, turns, causal_trace_json, created_at
                 FROM chain_battles WHERE id = ?1",
                params![id],
                |r| {
                    Ok(BattleRow {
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
                        trace_json: r.get(10)?,
                        created_at: r.get(11)?,
                    })
                },
            )
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(ChainBattleRecord {
            id: row.id,
            floor: row.floor as u32,
            fight_kind: serde_json::from_str(&format!("\"{}\"", row.fight_kind))?,
            left_name: row.left_name,
            right_name: row.right_name,
            left_team: serde_json::from_str(&row.left_json)?,
            right_team: serde_json::from_str(&row.right_json)?,
            seed: row.seed as u32,
            outcome: serde_json::from_str(&format!("\"{}\"", row.outcome))?,
            turns: row.turns as u32,
            causal_trace: serde_json::from_str(&row.trace_json)?,
            created_at: row.created_at,
        }))
    }

    fn build_chain_run_snapshot(
        &self,
        id: String,
        revision: u64,
        run: &ChainRun,
        pending_battle_id: Option<String>,
        last_fight_json: Option<String>,
    ) -> Result<ChainRunSnapshot, DbError> {
        let tower_height = self.chain_tower_height()?;
        let has_boss = self.chain_floor_has_boss(run.shop.floor)?;
        let pending_battle = match pending_battle_id {
            Some(ref bid) => self.get_chain_battle(bid)?,
            None => None,
        };
        let last_fight = match last_fight_json {
            Some(ref j) => Some(serde_json::from_str(j)?),
            None => None,
        };
        Ok(ChainRunSnapshot {
            id,
            revision,
            over: run.over(),
            run: run.redacted_for_client(),
            tower_height,
            has_boss,
            pending_battle,
            last_fight,
        })
    }

    pub fn get_active_chain_run(
        &self,
        player_id: &str,
    ) -> Result<Option<ChainRunSnapshot>, DbError> {
        struct RunRow {
            id: String,
            rev: i64,
            state_json: String,
            pending_id: Option<String>,
            last_fight_json: Option<String>,
        }
        let row = self
            .conn
            .query_row(
                "SELECT id, revision, state_json, pending_battle_id, last_fight_json
                 FROM chain_runs
                 WHERE player_id = ?1 AND status = 'active'
                 ORDER BY updated_at DESC LIMIT 1",
                params![player_id],
                |r| {
                    Ok(RunRow {
                        id: r.get(0)?,
                        rev: r.get(1)?,
                        state_json: r.get(2)?,
                        pending_id: r.get(3)?,
                        last_fight_json: r.get(4)?,
                    })
                },
            )
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        let run: ChainRun = serde_json::from_str(&row.state_json)?;
        Ok(Some(self.build_chain_run_snapshot(
            row.id,
            row.rev as u64,
            &run,
            row.pending_id,
            row.last_fight_json,
        )?))
    }

    pub fn start_or_resume_chain_run(
        &mut self,
        player_id: &str,
        force_new: bool,
        expected_run_id: Option<&str>,
        expected_revision: Option<u64>,
        fixture: Option<&str>,
        now: i64,
    ) -> Result<ChainRunSnapshot, DbError> {
        let walk_fixture = fixture == Some("walk");
        let stack_fixture = fixture == Some("stack");
        if !force_new
            && let Some(existing) = self.get_active_chain_run(player_id)?
            && !existing.over
            && existing.run.shop.is_walk_fixture == walk_fixture
            && existing.run.shop.is_stack_fixture == stack_fixture
        {
            return Ok(existing);
        }
        let run = if walk_fixture {
            ChainRun::walk_fixture(42, ChainEconomy::default(), walk_fixture_roster())
        } else if stack_fixture {
            ChainRun::stack_fixture()
        } else {
            ChainRun::new(OsRng.next_u64().max(1), ChainEconomy::default(), production_roster())
        };
        let state_json = serde_json::to_string(&run)?;
        let run_id = format!("cr_{}", random_token(10));
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if force_new
            && !walk_fixture
            && let Some((cur_id, cur_rev, cur_state)) = tx
                .query_row(
                    "SELECT id, revision, state_json FROM chain_runs
                     WHERE player_id = ?1 AND status = 'active'
                     ORDER BY updated_at DESC LIMIT 1",
                    params![player_id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)),
                )
                .optional()?
        {
            let cur_over = serde_json::from_str::<ChainRun>(&cur_state)
                .map(|r| r.over())
                .unwrap_or(false);
            if !cur_over {
                match (expected_run_id, expected_revision) {
                    (Some(exp_id), Some(exp_rev))
                        if exp_id == cur_id && exp_rev == cur_rev as u64 => {}
                    _ => {
                        return Err(DbError::Conflict(
                            "Run changed on another device — refreshed.".into(),
                        ));
                    }
                }
            }
        }
        tx.execute(
            "UPDATE chain_runs SET status = 'abandoned', updated_at = ?1
             WHERE player_id = ?2 AND status = 'active'",
            params![now, player_id],
        )?;
        tx.execute(
            "INSERT INTO chain_runs (id, player_id, status, revision, state_json, pending_battle_id, last_fight_json, created_at, updated_at)
             VALUES (?1, ?2, 'active', 1, ?3, NULL, NULL, ?4, ?4)",
            params![run_id, player_id, state_json, now],
        )?;
        tx.commit()?;
        self.build_chain_run_snapshot(run_id, 1, &run, None, None)
    }

    pub fn apply_chain_shop_action(
        &mut self,
        player_id: &str,
        run_id: &str,
        expected_revision: u64,
        action: ChainShopAction,
        now: i64,
    ) -> Result<ChainRunSnapshot, DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64, String, Option<String>, Option<String>)> = tx
            .query_row(
                "SELECT revision, state_json, pending_battle_id, last_fight_json
                 FROM chain_runs
                 WHERE id = ?1 AND player_id = ?2 AND status = 'active'",
                params![run_id, player_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((rev, state_json, pending_id, last_fight_json)) = row else {
            return Err(DbError::NotFound("Active chains run not found.".into()));
        };
        if rev as u64 != expected_revision {
            return Err(DbError::Conflict(
                "Run was updated elsewhere; reload to sync.".into(),
            ));
        }
        if pending_id.is_some() {
            return Err(DbError::Conflict(
                "Finish the current battle before shopping.".into(),
            ));
        }
        let mut run: ChainRun = serde_json::from_str(&state_json)?;
        if !run.is_shopping() {
            return Err(DbError::BadRequest("Run is not in shop phase.".into()));
        }
        let roster = roster_for_run(run.shop.is_walk_fixture);
        run.shop
            .apply_action(action, roster)
            .map_err(DbError::BadRequest)?;
        let next_rev = (rev as u64) + 1;
        let next_json = serde_json::to_string(&run)?;
        tx.execute(
            "UPDATE chain_runs SET revision = ?1, state_json = ?2, updated_at = ?3 WHERE id = ?4",
            params![next_rev as i64, next_json, now, run_id],
        )?;
        tx.commit()?;
        self.build_chain_run_snapshot(run_id.to_owned(), next_rev, &run, None, last_fight_json)
    }

    pub fn submit_chain_battle(
        &mut self,
        player: &PlayerInfo,
        run_id: &str,
        expected_revision: u64,
        requested_kind: ChainFight,
        now: i64,
    ) -> Result<(ChainRunSnapshot, ChainTowerSummary), DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64, String, Option<String>, Option<String>)> = tx
            .query_row(
                "SELECT revision, state_json, pending_battle_id, last_fight_json
                 FROM chain_runs
                 WHERE id = ?1 AND player_id = ?2 AND status = 'active'",
                params![run_id, player.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((rev, state_json, pending_id, last_fight_json)) = row else {
            return Err(DbError::NotFound("Active chains run not found.".into()));
        };
        if rev as u64 != expected_revision {
            return Err(DbError::Conflict(
                "Run was updated elsewhere; reload to sync.".into(),
            ));
        }
        if pending_id.is_some() {
            return Err(DbError::Conflict("A battle is already pending.".into()));
        }
        let mut run: ChainRun = serde_json::from_str(&state_json)?;
        if !run.is_shopping() {
            return Err(DbError::Conflict("Run is not ready for battle.".into()));
        }
        if run.shop.team.is_empty() {
            return Err(DbError::BadRequest(
                "Add at least one unit before battling.".into(),
            ));
        }

        let floor = run.shop.floor;
        let height: i64 = tx.query_row(
            "SELECT COALESCE(MAX(floor), 10) FROM chain_tower_floors",
            [],
            |r| r.get(0),
        )?;
        let height = height.max(1) as u32;
        if floor > height {
            return Err(DbError::Conflict("Floor exceeds current tower height.".into()));
        }

        let floor_boss: Option<(Option<String>, Option<String>, Option<String>)> = tx
            .query_row(
                "SELECT boss_player_id, boss_username, boss_team_json
                 FROM chain_tower_floors WHERE floor = ?1",
                params![floor],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let has_boss = floor >= FLOOR_BOSS_MIN
            && floor_boss
                .as_ref()
                .is_some_and(|(_, _, team)| team.is_some());

        let effective_kind = match requested_kind {
            ChainFight::Champion => {
                if floor != height {
                    return Err(DbError::Conflict("Tower summit grew — refreshed.".into()));
                }
                ChainFight::Champion
            }
            ChainFight::Boss => {
                if floor == height {
                    return Err(DbError::Conflict(
                        "This floor is now the summit Final Battle — refreshed.".into(),
                    ));
                }
                if floor < FLOOR_BOSS_MIN || !has_boss {
                    return Err(DbError::BadRequest(format!(
                        "Boss challenges are first eligible on floor {FLOOR_BOSS_MIN}."
                    )));
                }
                ChainFight::Boss
            }
            ChainFight::Climb => {
                if floor == height {
                    return Err(DbError::Conflict(
                        "You are at the summit — submit a Final Battle.".into(),
                    ));
                }
                ChainFight::Climb
            }
        };

        // Select opponent (NO Ghosts; submitted player/bot teams from floor 1).
        let (right_player_id, right_name, right_team): (Option<String>, String, Vec<ChainUnit>) =
            if run.shop.is_walk_fixture && floor == 1 && effective_kind == ChainFight::Climb {
                // Deterministic Walk Floor 1 opponent: Hypnotist 2/4 (no Ghost!).
                let roster = walk_fixture_roster();
                let hyp = ChainUnit::from_hero(roster.get("Hypnotist").expect("Hypnotist"));
                let bot_id: Option<String> = tx
                    .query_row(
                        "SELECT id FROM players WHERE is_bot = 1 ORDER BY id ASC LIMIT 1",
                        [],
                        |r| r.get(0),
                    )
                    .optional()?;
                (bot_id, "bot-chains-1".into(), vec![hyp])
            } else {
                match effective_kind {
                    ChainFight::Champion | ChainFight::Boss => {
                        let Some((pid, uname, Some(team_json))) = floor_boss else {
                            return Err(DbError::BadRequest("No boss on this floor.".into()));
                        };
                        (
                            pid,
                            uname.unwrap_or_else(|| "Champion".into()),
                            serde_json::from_str(&team_json)?,
                        )
                    }
                    ChainFight::Climb => {
                        let mut stmt = tx.prepare(
                            "SELECT player_id, username, is_bot, team_json
                             FROM chain_tower_challengers
                             WHERE floor = ?1
                             ORDER BY id DESC LIMIT ?2",
                        )?;
                        let rows: Vec<(Option<String>, String, i64, String)> = stmt
                            .query_map(params![floor, MAX_CHAIN_CHALLENGERS_PER_FLOOR], |r| {
                                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                            })?
                            .collect::<Result<Vec<_>, _>>()?;
                        drop(stmt);

                        if let Some((pid, uname, team_json)) = pick_challenger(&rows, &player.id) {
                            (pid, uname, serde_json::from_str(&team_json)?)
                        } else if let Some((pid, uname, Some(team_json))) = floor_boss {
                            (
                                pid,
                                uname.unwrap_or_else(|| "Floor Boss".into()),
                                serde_json::from_str(&team_json)?,
                            )
                        } else {
                            return Err(DbError::Internal(format!(
                                "No legal opponent seeded on floor {floor}"
                            )));
                        }
                    }
                }
            };

        let (left_team, seed) = run
            .begin_online_fight(effective_kind)
            .map_err(DbError::BadRequest)?;
        validate_chain_team(&left_team, "submitted player team").map_err(DbError::BadRequest)?;
        validate_chain_team(&right_team, "selected opponent team").map_err(DbError::Internal)?;

        let log = simulate_chains(&[left_team.clone(), right_team.clone()], seed);
        let won = log.outcome == ResultKind::Win;

        let battle_id = format!("cb_{}", random_short_id(8));
        let fight_kind_s = serde_json::to_string(&effective_kind)?;
        let fight_kind_s = fight_kind_s.trim_matches('"');
        let outcome_s = serde_json::to_string(&log.outcome)?;
        let outcome_s = outcome_s.trim_matches('"');
        let left_json = serde_json::to_string(&left_team)?;
        let right_json = serde_json::to_string(&right_team)?;
        let trace_json = serde_json::to_string(&log.causal_trace)?;

        tx.execute(
            "INSERT INTO chain_battles
             (id, floor, fight_kind, left_player_id, left_name, right_player_id, right_name,
              left_team_json, right_team_json, seed, outcome, turns, causal_trace_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                battle_id,
                floor,
                fight_kind_s,
                player.id,
                player.username,
                right_player_id,
                right_name,
                left_json,
                right_json,
                seed as i64,
                outcome_s,
                log.rounds.len() as i64,
                trace_json,
                now
            ],
        )?;

        // Apply Tower consequences atomically with battle resolution (never for verification fixtures).
        if !run.shop.is_walk_fixture && !run.shop.is_stack_fixture {
            match effective_kind {
                ChainFight::Climb => {
                    // Record player lineups on ALL floors including floors 1 and 2!
                    tx.execute(
                        "INSERT INTO chain_tower_challengers (floor, player_id, username, is_bot, team_json, created_at)
                         VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                        params![floor, player.id, player.username, left_json, now],
                    )?;
                    tx.execute(
                        "DELETE FROM chain_tower_challengers
                         WHERE floor = ?1 AND id NOT IN (
                           SELECT id FROM chain_tower_challengers WHERE floor = ?1 ORDER BY id DESC LIMIT ?2
                         )",
                        params![floor, MAX_CHAIN_CHALLENGERS_PER_FLOOR],
                    )?;
                }
                ChainFight::Boss => {
                    if won {
                        tx.execute(
                            "UPDATE chain_tower_floors
                             SET boss_team_json = ?1, boss_player_id = ?2, boss_username = ?3,
                                 boss_is_bot = 0, boss_claimed_at = ?4, boss_defenses = 0
                             WHERE floor = ?5",
                            params![left_json, player.id, player.username, now, floor],
                        )?;
                        tx.execute(
                            "INSERT INTO chain_tower_activity (kind, floor, winner_id, winner_name, loser_name, battle_id, created_at)
                             VALUES ('boss', ?1, ?2, ?3, ?4, ?5, ?6)",
                            params![floor, player.id, player.username, right_name, battle_id, now],
                        )?;
                    } else {
                        tx.execute(
                            "UPDATE chain_tower_floors SET boss_defenses = boss_defenses + 1 WHERE floor = ?1",
                            params![floor],
                        )?;
                    }
                }
                ChainFight::Champion => {
                    if won {
                        let new_floor = height + 1;
                        tx.execute(
                            "INSERT INTO chain_tower_floors
                             (floor, boss_team_json, boss_player_id, boss_username, boss_is_bot, boss_claimed_at, boss_defenses)
                             VALUES (?1, ?2, ?3, ?4, 0, ?5, 0)",
                            params![new_floor, left_json, player.id, player.username, now],
                        )?;
                        // Record winning lineup as challenger on both the fought summit floor and new floor.
                        for record_floor in [floor, new_floor] {
                            tx.execute(
                                "INSERT INTO chain_tower_challengers (floor, player_id, username, is_bot, team_json, created_at)
                                 VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                                params![record_floor, player.id, player.username, left_json, now],
                            )?;
                            tx.execute(
                                "DELETE FROM chain_tower_challengers
                                 WHERE floor = ?1 AND id NOT IN (
                                   SELECT id FROM chain_tower_challengers WHERE floor = ?1 ORDER BY id DESC LIMIT ?2
                                 )",
                                params![record_floor, MAX_CHAIN_CHALLENGERS_PER_FLOOR],
                            )?;
                        }
                        tx.execute(
                            "INSERT INTO chain_tower_activity (kind, floor, winner_id, winner_name, loser_name, battle_id, created_at)
                             VALUES ('champion', ?1, ?2, ?3, ?4, ?5, ?6)",
                            params![new_floor, player.id, player.username, right_name, battle_id, now],
                        )?;
                    } else {
                        tx.execute(
                            "UPDATE chain_tower_floors SET boss_defenses = boss_defenses + 1 WHERE floor = ?1",
                            params![floor],
                        )?;
                    }
                }
            }
        }

        let next_rev = (rev as u64) + 1;
        let next_state_json = serde_json::to_string(&run)?;
        tx.execute(
            "UPDATE chain_runs SET revision = ?1, state_json = ?2, pending_battle_id = ?3, updated_at = ?4
             WHERE id = ?5",
            params![next_rev as i64, next_state_json, battle_id, now, run_id],
        )?;
        tx.commit()?;

        let snap = self.build_chain_run_snapshot(
            run_id.to_owned(),
            next_rev,
            &run,
            Some(battle_id),
            last_fight_json,
        )?;
        let tower = self.chain_tower_summary()?;
        Ok((snap, tower))
    }

    pub fn settle_chain_battle(
        &mut self,
        player: &PlayerInfo,
        run_id: &str,
        expected_revision: u64,
        battle_id: &str,
        now: i64,
    ) -> Result<(ChainRunSnapshot, ChainTowerSummary), DbError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64, String, Option<String>)> = tx
            .query_row(
                "SELECT revision, state_json, pending_battle_id
                 FROM chain_runs
                 WHERE id = ?1 AND player_id = ?2 AND status = 'active'",
                params![run_id, player.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((rev, state_json, pending_id)) = row else {
            return Err(DbError::NotFound("Active chains run not found.".into()));
        };
        if rev as u64 != expected_revision {
            return Err(DbError::Conflict(
                "Run was updated elsewhere; reload to sync.".into(),
            ));
        }
        if battle_id.is_empty() || pending_id.as_deref() != Some(battle_id) {
            return Err(DbError::Conflict("Pending battle ID does not match.".into()));
        }
        let (floor, outcome_s, right_name): (i64, String, String) = tx.query_row(
            "SELECT floor, outcome, right_name FROM chain_battles WHERE id = ?1",
            params![battle_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let outcome: ResultKind = serde_json::from_str(&format!("\"{outcome_s}\""))?;
        let mut run: ChainRun = serde_json::from_str(&state_json)?;
        let roster = roster_for_run(run.shop.is_walk_fixture);
        let Some((fight, _team, _won)) = run.settle_online(outcome, roster) else {
            return Err(DbError::Conflict(
                "Run is not awaiting battle settlement.".into(),
            ));
        };

        let last_fight = ChainLastFightInfo {
            kind: fight,
            outcome,
            floor: floor as u32,
            battle_id: battle_id.to_owned(),
            opponent_name: right_name,
        };
        let last_fight_json = serde_json::to_string(&last_fight)?;
        let next_rev = (rev as u64) + 1;
        let next_state_json = serde_json::to_string(&run)?;
        let next_status = if run.over() { "finished" } else { "active" };
        tx.execute(
            "UPDATE chain_runs
             SET status = ?1, revision = ?2, state_json = ?3, pending_battle_id = NULL,
                 last_fight_json = ?4, updated_at = ?5
             WHERE id = ?6",
            params![
                next_status,
                next_rev as i64,
                next_state_json,
                last_fight_json,
                now,
                run_id
            ],
        )?;
        tx.commit()?;

        let snap = self.build_chain_run_snapshot(
            run_id.to_owned(),
            next_rev,
            &run,
            None,
            Some(last_fight_json),
        )?;
        let tower = self.chain_tower_summary()?;
        Ok((snap, tower))
    }
}
