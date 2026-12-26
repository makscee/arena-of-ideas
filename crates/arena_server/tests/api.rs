use arena_core::{
    chains::{
        fusion::ChainUnit,
        roster::walk_fixture_roster,
        shop::ChainEconomy,
        tower::{ChainRun, ChainTowerSeed, FLOOR_BOSS_MIN},
    },
    run::ResultKind,
};
use arena_server::{
    AppState,
    db::{ABILITY_CHAINS_SCHEMA_KIND, Db, now_unix},
    routes::{RateLimiter, SESSION_COOKIE, ServerConfig, build_router},
    telegram::{
        REPLY_DECLINED, REPLY_DONE, REPLY_NOT_YOURS, REPLY_TG_ALREADY_LINKED, TelegramUser,
        answer_start, answer_tap,
    },
};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::sync::Mutex;
use tower::ServiceExt;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn fresh_temp_dir(label: &str) -> PathBuf {
    let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "arena_server_{label}_{}_{}",
        std::process::id(),
        n
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn test_state(base_path: &str, public_base: &str, web_dir: PathBuf, tg: bool) -> AppState {
    let db = Db::open_in_memory().expect("in-memory db");
    AppState {
        db: Arc::new(Mutex::new(db)),
        config: Arc::new(ServerConfig {
            base_path: base_path.into(),
            public_base: public_base.into(),
            web_dir,
            telegram_enabled: tg,
            ..ServerConfig::default()
        }),
        limiter: Arc::new(RateLimiter::default()),
    }
}

async fn send_json_full(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Vec<String>, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        builder = builder.header(header::COOKIE, c);
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let set_cookies: Vec<String> = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(ToOwned::to_owned))
        .collect();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, set_cookies, val)
}

async fn send_json(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Option<String>, Value) {
    let (status, set_cookies, val) = send_json_full(app, method, uri, cookie, body).await;
    let first_pair = set_cookies
        .first()
        .map(|s| s.split(';').next().unwrap_or("").to_owned());
    (status, first_pair, val)
}

#[tokio::test]
async fn seeded_10_floor_tower_guest_run_revision_battle_and_mounted_replay_og() {
    let tmp = fresh_temp_dir("web_og");
    std::fs::write(
        tmp.join("index.html"),
        "<!doctype html><html><head><!-- ARENA_OG_START --><title>Arena</title><!-- ARENA_OG_END --></head><body>__PUBLIC_BASE__</body></html>",
    )
    .unwrap();

    let state = test_state("/arena-lab", "/arena-lab", tmp.clone(), true);
    let app = build_router(state);

    // 1. Seeded 10-floor Ability Chains tower present on boot (no Ghosts; works on mounted prefix).
    let (st, _, tower) = send_json(&app, "GET", "/arena-lab/api/tower", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tower["height"], 10);
    assert_eq!(tower["crown"]["floor"], 10);
    assert!(!tower["crown"]["team"].as_array().unwrap().is_empty());
    assert!(!tower["activity"].as_array().unwrap().is_empty());
    assert!(
        !tower["crown"]["ownerName"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("ghost")
    );

    // 2. CSRF protection rejects plain form POST.
    let form_req = Request::builder()
        .method("POST")
        .uri("/api/auth/guest")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("username=Alice"))
        .unwrap();
    let form_resp = app.clone().oneshot(form_req).await.unwrap();
    assert_eq!(form_resp.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // 3. Username validation & duplicate rejection.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "bot-hacker" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, cookie, body) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "Alice" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["player"]["username"], "Alice");
    let cookie = cookie.expect("session cookie");
    assert!(cookie.starts_with(&format!("{SESSION_COOKIE}=")));

    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "alice" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 4. Start a run, verify revision concurrency guard, buy a hero, verify persistence.
    let (st, _, started) = send_json(
        &app,
        "POST",
        "/api/run/start",
        Some(&cookie),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let run_id = started["run"]["id"].as_str().unwrap().to_owned();
    let rev1 = started["run"]["revision"].as_u64().unwrap();
    assert_eq!(started["run"]["over"], false);
    assert_eq!(started["run"]["run"]["shop"]["floor"], 1);
    assert_eq!(started["run"]["hasBoss"], false);

    // Stale revision rejected with 409 Conflict.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/action",
        Some(&cookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev1 + 99,
            "action": { "type": "buy", "offer": 0 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Valid revision succeeds and increments revision.
    let (st, _, bought) = send_json(
        &app,
        "POST",
        "/api/run/action",
        Some(&cookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev1,
            "action": { "type": "buy", "offer": 0 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev2 = bought["run"]["revision"].as_u64().unwrap();
    assert_eq!(rev2, rev1 + 1);
    assert_eq!(bought["run"]["run"]["shop"]["team"].as_array().unwrap().len(), 1);
    assert_eq!(
        bought["run"]["run"]["shop"]["gold"],
        ChainEconomy::default().starting_gold - ChainEconomy::default().buy_price(1)
    );

    // Replaying rev1 after rev2 committed is rejected.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/action",
        Some(&cookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev1,
            "action": { "type": "sell", "unit": 0 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _, me) = send_json(&app, "GET", "/api/me", Some(&cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["player"]["username"], "Alice");
    assert_eq!(me["activeRun"]["revision"], rev2);

    // 5. Submit Floor 1 climb fight -> faces a legal bot team (NEVER Ghosts!) & creates replay.
    let (st, _, fought) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&cookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev2,
            "kind": "climb"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev3 = fought["run"]["revision"].as_u64().unwrap();
    let battle = &fought["run"]["pendingBattle"];
    let battle_id = battle["id"].as_str().expect("battle id").to_owned();
    let right_name = battle["rightName"].as_str().expect("rightName").to_owned();
    assert_eq!(battle["floor"], 1);
    assert_eq!(battle["leftName"], "Alice");
    assert!(
        !right_name.to_lowercase().contains("ghost"),
        "Floor 1 opponent must never be a Ghost: {right_name}"
    );

    // Mounted replay URL advertises /arena-lab/b/<id> in og:url.
    let og_req = Request::builder()
        .method("GET")
        .uri(format!("/arena-lab/b/{battle_id}"))
        .body(Body::empty())
        .unwrap();
    let og_resp = app.clone().oneshot(og_req).await.unwrap();
    assert_eq!(og_resp.status(), StatusCode::OK);
    let og_html = String::from_utf8(
        og_resp.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(og_html.contains(&format!("Alice vs {right_name}")));
    assert!(
        og_html.contains(&format!("https://arena.makscee.ru/arena-lab/b/{battle_id}")),
        "mounted og:url missing prefix: {og_html}"
    );

    // Wrong battleId rejected on settle.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/settle",
        Some(&cookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev3,
            "battleId": "wrongid1"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 6. Settle advances to Floor 2 (still climb-only, hasBoss == false).
    let (st, _, settled) = send_json(
        &app,
        "POST",
        "/api/run/settle",
        Some(&cookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev3,
            "battleId": battle_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(settled["run"]["run"]["shop"]["floor"], 2);
    assert_eq!(settled["run"]["hasBoss"], false);
    assert!(settled["run"]["pendingBattle"].is_null());
    assert_eq!(settled["run"]["lastFight"]["battleId"], battle_id);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn floor_1_2_lineups_recorded_floor_3_boss_concurrent_summit_and_rename() {
    let dir = fresh_temp_dir("floor_rules");
    let db_path = dir.join("tower.db");
    let db = Db::open(&db_path).expect("temp db");
    let state = AppState {
        db: Arc::new(Mutex::new(db)),
        config: Arc::new(ServerConfig {
            web_dir: dir.clone(),
            ..ServerConfig::default()
        }),
        limiter: Arc::new(RateLimiter::default()),
    };
    let app = build_router(state.clone());

    let (st, c1, p1_body) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "AlphaChamp" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let c1 = c1.unwrap();
    let p1_id = p1_body["player"]["id"].as_str().unwrap().to_owned();

    let (st, c2, p2_body) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "BetaChallenger" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let c2 = c2.unwrap();
    let p2_id = p2_body["player"]["id"].as_str().unwrap().to_owned();

    // Start runs for both players.
    let (_, _, s1) = send_json(&app, "POST", "/api/run/start", Some(&c1), Some(json!({}))).await;
    let r1_id = s1["run"]["id"].as_str().unwrap().to_owned();
    let rev1 = s1["run"]["revision"].as_u64().unwrap();
    let (_, _, b1) = send_json(
        &app,
        "POST",
        "/api/run/action",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "action": { "type": "buy", "offer": 0 } })),
    )
    .await;
    let rev1 = b1["run"]["revision"].as_u64().unwrap();

    // Floor 1 rejects Boss Battle (climb-only on floors 1-2).
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "kind": "boss" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Floor 1 Climb records AlphaChamp's lineup into Floor 1 challengers!
    let (st, _, f1) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "kind": "climb" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let f1_bid = f1["run"]["pendingBattle"]["id"].as_str().unwrap().to_owned();
    let rev1 = f1["run"]["revision"].as_u64().unwrap();
    let (st, _, settled1) = send_json(
        &app,
        "POST",
        "/api/run/settle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "battleId": f1_bid })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev1 = settled1["run"]["revision"].as_u64().unwrap();
    assert_eq!(settled1["run"]["run"]["shop"]["floor"], 2);
    assert_eq!(settled1["run"]["hasBoss"], false);

    // Floor 2 rejects Boss Battle and records player lineup on Climb!
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "kind": "boss" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _, f2) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "kind": "climb" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let f2_bid = f2["run"]["pendingBattle"]["id"].as_str().unwrap().to_owned();
    let rev1 = f2["run"]["revision"].as_u64().unwrap();
    let (st, _, settled2) = send_json(
        &app,
        "POST",
        "/api/run/settle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "battleId": f2_bid })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(settled2["run"]["run"]["shop"]["floor"], FLOOR_BOSS_MIN);
    assert_eq!(settled2["run"]["hasBoss"], true, "Floor 3 must enable Boss Battle");

    // Verify AlphaChamp's lineups were recorded on BOTH Floor 1 and Floor 2.
    {
        let inspect = rusqlite::Connection::open(&db_path).unwrap();
        let f1_human: i64 = inspect
            .query_row(
                "SELECT COUNT(*) FROM chain_tower_challengers WHERE floor = 1 AND player_id = ?1 AND is_bot = 0",
                rusqlite::params![p1_id],
                |r| r.get(0),
            )
            .unwrap();
        let f2_human: i64 = inspect
            .query_row(
                "SELECT COUNT(*) FROM chain_tower_challengers WHERE floor = 2 AND player_id = ?1 AND is_bot = 0",
                rusqlite::params![p1_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(f1_human, 1, "Floor 1 must record human player lineup");
        assert_eq!(f2_human, 1, "Floor 2 must record human player lineup");
    }

    // Helper to position a player on a target floor with a tuned legal team.
    let set_floor_team = |db: &Db, player_id: &str, floor: u32, pwr: u16, hp: u16| -> (String, u64) {
        let snap = db.get_active_chain_run(player_id).unwrap().unwrap();
        let roster = walk_fixture_roster();
        let mut run = ChainRun::new(42, ChainEconomy::default(), roster);
        run.shop.floor = floor;
        let mut u = ChainUnit::from_hero(roster.get("Hypnotist").unwrap());
        u.power = pwr;
        u.health = hp;
        run.shop.team = vec![u.clone(), u.clone(), u];
        let json = serde_json::to_string(&run).unwrap();
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute(
            "UPDATE chain_runs SET state_json = ?1 WHERE id = ?2",
            rusqlite::params![json, snap.id],
        )
        .unwrap();
        (snap.id, snap.revision)
    };

    // Concurrent Floor 3 Boss fight: Alpha wins -> atomically becomes Floor 3 boss;
    // Beta (submitting BEFORE Alpha settles!) must face Alpha, not the displaced bot!
    let (_, _, _) = send_json(&app, "POST", "/api/run/start", Some(&c2), Some(json!({}))).await;
    let (r1, rev1, r2, rev2) = {
        let db = state.db.lock().await;
        let (r1, rev1) = set_floor_team(&db, &p1_id, 3, 50, 80);
        let (r2, rev2) = set_floor_team(&db, &p2_id, 3, 10, 20);
        (r1, rev1, r2, rev2)
    };

    let (st, _, s1) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1, "expectedRevision": rev1, "kind": "boss" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(s1["run"]["pendingBattle"]["outcome"], "win");
    assert_eq!(s1["tower"]["activity"][0]["kind"], "boss");
    assert_eq!(s1["tower"]["activity"][0]["floor"], 3);
    assert_eq!(s1["tower"]["activity"][0]["winnerName"], "AlphaChamp");

    let (st, _, s2) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c2),
        Some(json!({ "runId": r2, "expectedRevision": rev2, "kind": "boss" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        s2["run"]["pendingBattle"]["rightName"], "AlphaChamp",
        "Concurrent Floor 3 Boss challenger must face newly crowned AlphaChamp"
    );
    assert_eq!(s2["run"]["pendingBattle"]["outcome"], "loss");

    // Settle both Floor 3 Boss battles (Boss is terminal -> over == true).
    let (st, _, fin1) = send_json(
        &app,
        "POST",
        "/api/run/settle",
        Some(&c1),
        Some(json!({
            "runId": r1,
            "expectedRevision": s1["run"]["revision"],
            "battleId": s1["run"]["pendingBattle"]["id"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fin1["run"]["over"], true);
    let (st, _, fin2) = send_json(
        &app,
        "POST",
        "/api/run/settle",
        Some(&c2),
        Some(json!({
            "runId": r2,
            "expectedRevision": s2["run"]["revision"],
            "battleId": s2["run"]["pendingBattle"]["id"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fin2["run"]["over"], true);

    // Rename AlphaChamp -> AlphaRenamed and confirm Floor 3 boss + Floor 1 challenger labels sync.
    let (st, _, renamed) = send_json(
        &app,
        "POST",
        "/api/auth/rename",
        Some(&c1),
        Some(json!({ "username": "AlphaRenamed" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(renamed["player"]["username"], "AlphaRenamed");
    {
        let inspect = rusqlite::Connection::open(&db_path).unwrap();
        let (boss_name, defenses): (String, u32) = inspect
            .query_row(
                "SELECT boss_username, boss_defenses FROM chain_tower_floors WHERE floor = 3",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(boss_name, "AlphaRenamed");
        assert_eq!(defenses, 1);
    }

    // Growing summit on Floor 10: AlphaRenamed wins -> Tower grows to 11 immediately;
    // concurrent stale Champion challenge by BetaChallenger on Floor 10 is rejected with 409!
    let (_, _, _) = send_json(&app, "POST", "/api/run/start", Some(&c1), Some(json!({}))).await;
    let (_, _, _) = send_json(&app, "POST", "/api/run/start", Some(&c2), Some(json!({}))).await;
    let (r1, rev1, r2, rev2) = {
        let db = state.db.lock().await;
        let (r1, rev1) = set_floor_team(&db, &p1_id, 10, 60, 90);
        let (r2, rev2) = set_floor_team(&db, &p2_id, 10, 60, 90);
        (r1, rev1, r2, rev2)
    };
    let (st, _, champ1) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1, "expectedRevision": rev1, "kind": "champion" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(champ1["tower"]["height"], 11);
    assert_eq!(champ1["tower"]["crown"]["floor"], 11);
    assert_eq!(champ1["tower"]["crown"]["ownerName"], "AlphaRenamed");
    assert_eq!(champ1["tower"]["activity"][0]["kind"], "champion");
    assert_eq!(champ1["tower"]["activity"][0]["floor"], 11);

    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c2),
        Some(json!({ "runId": r2, "expectedRevision": rev2, "kind": "champion" })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "Stale Floor 10 Champion battle after summit grew to 11 must return 409 Conflict"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn clean_reset_legacy_guard_stale_cookie_recovery_and_restart_persistence() {
    let dir = fresh_temp_dir("clean_reset");
    let db_path = dir.join("arena.db");
    let tg_env = dir.join("telegram.env");
    let plist_file = dir.join("ru.makscee.arena-holding.plist");
    std::fs::write(&tg_env, "ARENA_TELEGRAM_BOT_TOKEN=fake-preserved-token\n").unwrap();
    std::fs::write(&plist_file, "<plist>preserved</plist>\n").unwrap();

    // 1. Create a legacy pre-Ability-Chains SQLite DB with old accounts, sessions, codes, runs,
    // battles, replays, activity, and Ghost tower records.
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE players (id TEXT PRIMARY KEY, username TEXT NOT NULL);
             CREATE TABLE sessions (token_hash TEXT PRIMARY KEY, player_id TEXT NOT NULL);
             CREATE TABLE telegram_codes (code_hash TEXT PRIMARY KEY);
             CREATE TABLE tower_floors (floor INTEGER PRIMARY KEY, boss_username TEXT);
             CREATE TABLE tower_challengers (id INTEGER PRIMARY KEY AUTOINCREMENT, floor INTEGER);
             CREATE TABLE battles (id TEXT PRIMARY KEY, floor INTEGER);
             CREATE TABLE tower_activity (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT);
             CREATE TABLE runs (id TEXT PRIMARY KEY, player_id TEXT NOT NULL);
             INSERT INTO players VALUES ('p_old', 'OldPlayer');
             INSERT INTO sessions VALUES ('oldhash', 'p_old');
             INSERT INTO telegram_codes VALUES ('oldcode');
             INSERT INTO tower_floors VALUES (1, 'Ghost');
             INSERT INTO battles VALUES ('legacy99', 1);
             INSERT INTO tower_activity (kind) VALUES ('champion');
             INSERT INTO runs VALUES ('r_old', 'p_old');",
        )
        .unwrap();
    }

    // 2. Ordinary Db::open MUST refuse to boot or silently wipe a legacy DB!
    let refused = Db::open(&db_path);
    assert!(
        refused.is_err(),
        "Ordinary server boot must refuse legacy DB instead of silently wiping"
    );
    let err_msg = refused.err().unwrap().to_string();
    assert!(
        err_msg.contains("clean-reset-arena-db.sh"),
        "Error must point to explicit clean reset procedure: {err_msg}"
    );

    // 3. Explicit one-time clean reset wipes all old game data and seeds a fresh legal 10-floor Tower.
    let report = Db::clean_reset_file(&db_path, None).expect("clean reset succeeds");
    assert_eq!(report.schema_kind, ABILITY_CHAINS_SCHEMA_KIND);
    assert_eq!(report.tower_height, 10);
    assert!(report.seeded_challengers >= 10);
    assert_eq!(report.human_players, 0);
    assert_eq!(report.sessions, 0);
    assert_eq!(report.telegram_codes, 0);
    assert_eq!(report.runs, 0);
    assert_eq!(report.battles, 0);

    // Deployment config & credentials in sibling paths are completely untouched.
    assert_eq!(
        std::fs::read_to_string(&tg_env).unwrap(),
        "ARENA_TELEGRAM_BOT_TOKEN=fake-preserved-token\n"
    );
    assert_eq!(
        std::fs::read_to_string(&plist_file).unwrap(),
        "<plist>preserved</plist>\n"
    );

    // 4. Boot server against freshly reset DB and verify stale client cookie + legacy replay recovery.
    let stale_cookie = format!("{SESSION_COOKIE}=stale-token-from-before-reset");
    let (fresh_cookie, new_battle_id, new_run_id) = {
        let db = Db::open(&db_path).expect("reopen freshly reset db");
        let state = AppState {
            db: Arc::new(Mutex::new(db)),
            config: Arc::new(ServerConfig {
                web_dir: dir.clone(),
                telegram_enabled: true,
                ..ServerConfig::default()
            }),
            limiter: Arc::new(RateLimiter::default()),
        };
        let app = build_router(state);

        // Stale cookie on GET /api/me -> player: null AND Set-Cookie clears arena_sid!
        let (st, cookies, me_stale) =
            send_json_full(&app, "GET", "/api/me", Some(&stale_cookie), None).await;
        assert_eq!(st, StatusCode::OK);
        assert!(me_stale["player"].is_null());
        assert_eq!(me_stale["tower"]["height"], 10);
        assert!(
            cookies.iter().any(|c| c.contains("arena_sid=;") && c.contains("Max-Age=0")),
            "GET /api/me must actively clear stale arena_sid cookie: {cookies:?}"
        );

        // Stale cookie on protected POST /api/run/start -> 401 AND Set-Cookie clears arena_sid!
        let (st, cookies, _) = send_json_full(
            &app,
            "POST",
            "/api/run/start",
            Some(&stale_cookie),
            Some(json!({})),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        assert!(
            cookies.iter().any(|c| c.contains("arena_sid=;") && c.contains("Max-Age=0")),
            "401 response must actively clear stale arena_sid cookie: {cookies:?}"
        );

        // Old pre-reset replay link returns 404 (no legacy playback).
        let (st, _, _) = send_json(&app, "GET", "/api/battles/legacy99", None, None).await;
        assert_eq!(st, StatusCode::NOT_FOUND);

        // Fresh guest signup works even if browser still sends stale cookie, then plays Floor 1 -> Floor 2.
        let (st, new_cookie, _) = send_json(
            &app,
            "POST",
            "/api/auth/guest",
            Some(&stale_cookie),
            Some(json!({ "username": "RestartHero" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let new_cookie = new_cookie.expect("new session cookie");

        let (st, _, started) =
            send_json(&app, "POST", "/api/run/start", Some(&new_cookie), Some(json!({}))).await;
        assert_eq!(st, StatusCode::OK);
        let run_id = started["run"]["id"].as_str().unwrap().to_owned();
        let rev = started["run"]["revision"].as_u64().unwrap();

        let (st, _, bought) = send_json(
            &app,
            "POST",
            "/api/run/action",
            Some(&new_cookie),
            Some(json!({ "runId": run_id, "expectedRevision": rev, "action": { "type": "buy", "offer": 0 } })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let rev = bought["run"]["revision"].as_u64().unwrap();

        let (st, _, fought) = send_json(
            &app,
            "POST",
            "/api/run/battle",
            Some(&new_cookie),
            Some(json!({ "runId": run_id, "expectedRevision": rev, "kind": "climb" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let bid = fought["run"]["pendingBattle"]["id"].as_str().unwrap().to_owned();
        let rev = fought["run"]["revision"].as_u64().unwrap();

        let (st, _, settled) = send_json(
            &app,
            "POST",
            "/api/run/settle",
            Some(&new_cookie),
            Some(json!({ "runId": run_id, "expectedRevision": rev, "battleId": bid })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(settled["run"]["run"]["shop"]["floor"], 2);
        (new_cookie, bid, run_id)
    };

    // 5. Simulate server restart (ordinary boot, no reset): ALL new progress must survive!
    {
        let db = Db::open(&db_path).expect("restart opens existing ability_chains_v1 db");
        let state = AppState {
            db: Arc::new(Mutex::new(db)),
            config: Arc::new(ServerConfig {
                web_dir: dir.clone(),
                telegram_enabled: true,
                ..ServerConfig::default()
            }),
            limiter: Arc::new(RateLimiter::default()),
        };
        let app = build_router(state);

        let (st, _, me) = send_json(&app, "GET", "/api/me", Some(&fresh_cookie), None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(me["player"]["username"], "RestartHero");
        assert_eq!(me["activeRun"]["id"], new_run_id);
        assert_eq!(me["activeRun"]["run"]["shop"]["floor"], 2);
        assert_eq!(me["activeRun"]["lastFight"]["battleId"], new_battle_id);

        let (st, _, replay) = send_json(
            &app,
            "GET",
            &format!("/api/battles/{new_battle_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(replay["id"], new_battle_id);
        assert_eq!(replay["leftName"], "RestartHero");
    }

    // 6. Rejected short seed (e.g. 2 floors or 9 floors) MUST fail BEFORE deleting/modifying DB!
    let full_seed =
        ChainTowerSeed::from_legal_runs(walk_fixture_roster(), ChainEconomy::default(), 777, 10, 24);
    let mut two_floor_seed = full_seed.clone();
    two_floor_seed.floors.truncate(2);
    assert!(
        Db::clean_reset_file(&db_path, Some(&two_floor_seed)).is_err(),
        "2-floor seed must be rejected before deleting existing DB"
    );
    let mut nine_floor_seed = full_seed.clone();
    nine_floor_seed.floors.truncate(9);
    assert!(
        Db::clean_reset_file(&db_path, Some(&nine_floor_seed)).is_err(),
        "9-floor seed must be rejected before deleting existing DB"
    );
    // Existing RestartHero progress must still be intact after rejected seed resets!
    {
        let db = Db::open(&db_path).expect("db preserved after rejected seeds");
        let existing_battle = db.get_chain_battle(&new_battle_id).unwrap();
        assert!(
            existing_battle.is_some(),
            "Previous DB contents must be preserved when clean_reset_file rejects an invalid seed"
        );
    }

    // 7. Valid 10-floor custom ChainTowerSeed injection (Slice 8 seeding contract) works cleanly on reset.
    let custom_report = Db::clean_reset_file(&db_path, Some(&full_seed)).expect("custom seed reset");
    assert_eq!(custom_report.tower_height, 10);
    assert_eq!(custom_report.seed_source, full_seed.source);

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn telegram_poll_secret_guest_binding_conflict_and_cancel() {
    let state = test_state("", "", std::env::temp_dir(), true);
    let app = build_router(state.clone());

    let (st, guest_cookie, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "MaksGuest" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let guest_cookie = guest_cookie.unwrap();

    // Start Telegram linking as MaksGuest.
    let (st, _, start) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/start",
        Some(&guest_cookie),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(start["mode"], "link");
    let code = start["code"].as_str().unwrap().to_owned();
    let poll_secret = start["pollSecret"].as_str().unwrap().to_owned();
    assert!(!start["url"].as_str().unwrap().contains(&poll_secret));

    let tg_user = TelegramUser {
        id: 193835258,
        is_bot: false,
        first_name: "Maks".into(),
        last_name: None,
        username: Some("makscee".into()),
    };
    let stranger = TelegramUser {
        id: 999999,
        is_bot: false,
        first_name: "Eve".into(),
        last_name: None,
        username: None,
    };

    let yes_data = {
        let mut db = state.db.lock().await;
        let reply = answer_start(&mut db, &tg_user, &code, now_unix());
        assert_eq!(reply.buttons.len(), 2);
        reply.buttons[0].callback_data.clone()
    };

    // Stranger cannot tap Yes button.
    {
        let mut db = state.db.lock().await;
        let tap = answer_tap(&mut db, &stranger, &yes_data, now_unix());
        assert_eq!(tap.text, REPLY_NOT_YOURS);
    }

    // Real owner taps Yes.
    {
        let mut db = state.db.lock().await;
        let tap = answer_tap(&mut db, &tg_user, &yes_data, now_unix());
        assert_eq!(tap.text, REPLY_DONE);
    }

    // Wrong pollSecret gets 401.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        None,
        Some(json!({ "code": code, "pollSecret": "wrong-secret" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Missing initiating guest cookie gets 401 on link.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        None,
        Some(json!({ "code": code, "pollSecret": poll_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Initiating browser with both pollSecret and guest cookie succeeds (single-use).
    let (st, linked_cookie, poll) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        Some(&guest_cookie),
        Some(json!({ "code": code, "pollSecret": poll_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(poll["status"], "ready");
    assert_eq!(poll["player"]["username"], "MaksGuest");
    assert_eq!(poll["player"]["telegramLinked"], true);
    assert!(linked_cookie.is_some());

    // Second guest trying to link already-linked Telegram gets declined without swapping session.
    let (st, guest2_cookie, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "SecondGuest" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let guest2_cookie = guest2_cookie.unwrap();
    let (st, _, start_conflict) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/start",
        Some(&guest2_cookie),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let c_code = start_conflict["code"].as_str().unwrap().to_owned();
    let c_secret = start_conflict["pollSecret"].as_str().unwrap().to_owned();
    {
        let mut db = state.db.lock().await;
        let reply = answer_start(&mut db, &tg_user, &c_code, now_unix());
        assert_eq!(reply.text, REPLY_TG_ALREADY_LINKED);
        assert!(reply.buttons.is_empty());
    }
    let (st, _, poll_conflict) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        Some(&guest2_cookie),
        Some(json!({ "code": c_code, "pollSecret": c_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(poll_conflict["status"], "declined");
    let (st, _, me2) = send_json(&app, "GET", "/api/me", Some(&guest2_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me2["player"]["username"], "SecondGuest");

    // Server-side cancellation invalidates the challenge immediately.
    let (st, _, start_cancel) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/start",
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let x_code = start_cancel["code"].as_str().unwrap().to_owned();
    let x_secret = start_cancel["pollSecret"].as_str().unwrap().to_owned();
    let (st, _, cancelled) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/cancel",
        None,
        Some(json!({ "code": x_code, "pollSecret": x_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cancelled["cancelled"], true);
    let (st, _, poll_after_cancel) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        None,
        Some(json!({ "code": x_code, "pollSecret": x_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(poll_after_cancel["status"], "expired");

    // Decline flow on logged-out login.
    let (st, _, start_dec) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/start",
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let d_code = start_dec["code"].as_str().unwrap().to_owned();
    let d_secret = start_dec["pollSecret"].as_str().unwrap().to_owned();
    {
        let mut db = state.db.lock().await;
        let reply = answer_start(&mut db, &tg_user, &d_code, now_unix());
        let no_data = reply.buttons[1].callback_data.clone();
        let tap = answer_tap(&mut db, &tg_user, &no_data, now_unix());
        assert_eq!(tap.text, REPLY_DECLINED);
    }
    let (st, _, poll_dec) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        None,
        Some(json!({ "code": d_code, "pollSecret": d_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(poll_dec["status"], "declined");
}

#[tokio::test]
async fn telegram_endpoints_return_503_when_disabled() {
    let state = test_state("", "", std::env::temp_dir(), false);
    let app = build_router(state);
    let (st, _, me) = send_json(&app, "GET", "/api/me", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["telegram"]["enabled"], false);

    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/start",
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn starter_boss_rejected_force_new_requires_revision_and_authed_guest_blocked() {
    let state = test_state("", "", std::env::temp_dir(), false);
    let app = build_router(state);

    let (st, c1, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "AlphaChamp" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let c1 = c1.unwrap();

    // Already authenticated session cannot silently create a new guest.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        Some(&c1),
        Some(json!({ "username": "ReplacementGuest" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (_, _, s1) = send_json(&app, "POST", "/api/run/start", Some(&c1), Some(json!({}))).await;
    let r1_id = s1["run"]["id"].as_str().unwrap().to_owned();
    let rev1 = s1["run"]["revision"].as_u64().unwrap();

    // forceNew without expectedRunId & expectedRevision is rejected with 409.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/start",
        Some(&c1),
        Some(json!({ "forceNew": true })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _, b1) = send_json(
        &app,
        "POST",
        "/api/run/action",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "action": { "type": "buy", "offer": 0 } })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev1 = b1["run"]["revision"].as_u64().unwrap();

    // Boss Battle blocked on floor 1; Champion fight blocked on floor 1 != summit.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "kind": "boss" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/run/battle",
        Some(&c1),
        Some(json!({ "runId": r1_id, "expectedRevision": rev1, "kind": "champion" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[tokio::test]
async fn chains_walk_api_fixture_guard_floor_rules_and_replay() {
    // 1. Default server rejects fixture="walk" (verification-only fixture guard).
    let state_default = test_state("", "", std::env::temp_dir(), false);
    let app_default = build_router(state_default);
    let (st, cookie, _) = send_json(
        &app_default,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "NormalUser" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let cookie = cookie.unwrap();

    for fixture in ["walk", "stack"] {
        let (st, _, _) = send_json(
            &app_default,
            "POST",
            "/api/chains/run/start",
            Some(&cookie),
            Some(json!({ "fixture": fixture })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }

    // Normal run starts with empty team (no guaranteed triple) and no boss on floor 1.
    let (st, _, normal_run) = send_json(
        &app_default,
        "POST",
        "/api/chains/run/start",
        Some(&cookie),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(normal_run["run"]["run"]["shop"]["is_walk_fixture"], false);
    assert_eq!(
        normal_run["run"]["run"]["shop"]["team"].as_array().unwrap().len(),
        0
    );
    assert_eq!(normal_run["run"]["hasBoss"], false);

    fn check_opening(shop: &Value) {
        let roster = arena_core::chains::production_roster();
        assert_eq!(shop["is_walk_fixture"], false);
        let offers = shop["offers"].as_array().unwrap();
        assert!(!offers.is_empty());
        for offer in offers {
            let hero = &offer["hero"];
            let approved = roster.get(hero["name"].as_str().unwrap()).unwrap();
            assert_eq!(approved.tier, 1);
            assert_eq!(hero, &json!(approved));
        }
    }
    check_opening(&normal_run["run"]["run"]["shop"]);
    let (st, _, rerolled) = send_json(
        &app_default,
        "POST",
        "/api/chains/run/action",
        Some(&cookie),
        Some(json!({
            "runId": normal_run["run"]["id"],
            "expectedRevision": normal_run["run"]["revision"],
            "action": { "type": "reroll" }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    check_opening(&rerolled["run"]["run"]["shop"]);

    // 2. Test-fixture-enabled server executes the full Walk end-to-end.
    let db = Db::open_in_memory().expect("in-memory db");
    let state = AppState {
        db: Arc::new(Mutex::new(db)),
        config: Arc::new(ServerConfig {
            allow_test_fixtures: true,
            ..ServerConfig::default()
        }),
        limiter: Arc::new(RateLimiter::default()),
    };
    let app = build_router(state);
    let (st, wcookie, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({ "username": "WalkTester" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let wcookie = wcookie.unwrap();

    let (st, _, started) = send_json(
        &app,
        "POST",
        "/api/chains/run/start",
        Some(&wcookie),
        Some(json!({ "fixture": "walk" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let run_id = started["run"]["id"].as_str().unwrap().to_owned();
    let rev1 = started["run"]["revision"].as_u64().unwrap();
    assert_eq!(started["run"]["run"]["shop"]["is_walk_fixture"], true);
    assert_eq!(started["run"]["hasBoss"], false);

    // Floor 1 rejects Boss battle (climb-only on floors 1-2).
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/chains/run/battle",
        Some(&wcookie),
        Some(json!({ "runId": run_id, "expectedRevision": rev1, "kind": "boss" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // A forged target cannot redirect the discount. The failure must not spend
    // gold, sell the offer, or advance the revision.
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/chains/run/action",
        Some(&wcookie),
        Some(json!({
            "runId": run_id, "expectedRevision": rev1,
            "action": { "type": "buy", "offer": 0, "stack": 0 }
        })),
    ).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(serde_json::from_value::<arena_core::chains::ChainShopAction>(
        json!({"type": "stack_team", "from": 1, "to": 2})
    ).is_err());

    // Even without a target the server must stack instead of creating a body.
    let (st, _, stacked) = send_json(
        &app,
        "POST",
        "/api/chains/run/action",
        Some(&wcookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev1,
            "action": { "type": "buy", "offer": 0 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev2 = stacked["run"]["revision"].as_u64().unwrap();
    assert_eq!(stacked["run"]["run"]["shop"]["team"][1]["triple_ready"], true);

    let shop = &stacked["run"]["run"]["shop"];
    assert_eq!(shop["gold"], 2);
    assert_eq!(shop["team"].as_array().unwrap().len(), 3);
    assert_eq!(shop["team"][1]["chain"][0]["copies"], 3);
    assert_eq!(shop["team"][1]["chain"][0]["level"], 4);

    // Fuse Magic Missile 4 -> Plague 1 retaining Caster's body/condition (left).
    let (st, _, fused) = send_json(
        &app,
        "POST",
        "/api/chains/run/action",
        Some(&wcookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev2,
            "action": {
                "type": "fuse",
                "left": 1,
                "right": 2,
                "choice": { "keep_body": "left", "chain_order": "left_then_right" }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev3 = fused["run"]["revision"].as_u64().unwrap();
    assert_eq!(fused["run"]["run"]["shop"]["team"].as_array().unwrap().len(), 2);

    // Battle on Floor 1: Magic Missile 4 lethal hit -> Plague infects on impact -> raises Skeleton!
    let (st, _, fought) = send_json(
        &app,
        "POST",
        "/api/chains/run/battle",
        Some(&wcookie),
        Some(json!({ "runId": run_id, "expectedRevision": rev3, "kind": "climb" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev4 = fought["run"]["revision"].as_u64().unwrap();
    let battle = &fought["run"]["pendingBattle"];
    let battle_id = battle["id"].as_str().unwrap().to_owned();
    assert_eq!(battle["outcome"], "win");
    assert_ne!(battle["rightName"], "Ghost");
    let trace = battle["causalTrace"].as_array().unwrap();
    assert!(
        trace.iter().any(|e| e["ability"] == "MagicMissile" && e["strength"] == 4 && e["lethal_contact"] == true),
        "expected lethal MagicMissile in trace: {trace:?}"
    );
    assert!(
        trace.iter().any(|e| e["raised_skeleton"].is_array()),
        "expected friendly Skeleton raised in trace: {trace:?}"
    );

    // Settle -> reaches Floor 2 shop with lastFight.battleId persisted.
    let (st, _, settled) = send_json(
        &app,
        "POST",
        "/api/chains/run/settle",
        Some(&wcookie),
        Some(json!({ "runId": run_id, "expectedRevision": rev4, "battleId": battle_id })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(settled["run"]["run"]["shop"]["floor"], 2);
    assert_eq!(settled["run"]["lastFight"]["battleId"], battle_id);

    // Reload (/api/chains/me) recovers Floor 2 + lastFight, and /api/chains/battles/{id} replays identical fight!
    let (st, _, me) = send_json(&app, "GET", "/api/chains/me", Some(&wcookie), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["activeRun"]["run"]["shop"]["floor"], 2);
    assert_eq!(me["activeRun"]["lastFight"]["battleId"], battle_id);

    let (st, _, replay) = send_json(
        &app,
        "GET",
        &format!("/api/chains/battles/{battle_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(replay["id"], battle_id);
    assert_eq!(replay["outcome"], "win");
    assert_eq!(replay["causalTrace"], battle["causalTrace"]);
    // Continuing a Walk after reload keeps its original run, floor and roster.
    let (st, _, resumed) = send_json(
        &app,
        "POST",
        "/api/chains/run/start",
        Some(&wcookie),
        Some(json!({ "fixture": "walk" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resumed["run"], me["activeRun"]);

    // Starting normally after a Walk must not resume the verification shop.
    let (st, _, fresh) = send_json(
        &app,
        "POST",
        "/api/chains/run/start",
        Some(&wcookie),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_ne!(fresh["run"]["id"], run_id);
    check_opening(&fresh["run"]["run"]["shop"]);
    assert_eq!(ResultKind::Win, ResultKind::Win);
}

#[test]
fn deploy_script_never_runs_background_db_reset() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let deploy = std::fs::read_to_string(manifest_dir.join("../../scripts/deploy-arena-online.sh"))
        .expect("read deploy-arena-online.sh");
    // Only check non-comment lines so guardrail comments can mention clean-reset-arena-db.sh.
    let active_lines: String = deploy
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !active_lines.contains("--clean-reset-db"),
        "ordinary deploy must never invoke --clean-reset-db"
    );
    assert!(
        !active_lines.contains("rm ") && !active_lines.contains("rm\t"),
        "ordinary deploy must never delete database files"
    );
    assert!(
        deploy.contains("plutil -lint"),
        "deploy script must validate plist before bootstrap"
    );

    // S5/S9 regression: clean-reset-arena-db.sh --local must refuse mixed-case live DB paths;
    // pass --server-bin /usr/bin/false so a guard regression can never touch production data.
    let reset_script = manifest_dir.join("../../scripts/clean-reset-arena-db.sh");
    let mixed = std::process::Command::new(&reset_script)
        .args([
            "--local",
            "/Users/Admin/Arena-Online/Data/Arena.db",
            "--yes-wipe-arena-db",
            "--server-bin",
            "/usr/bin/false",
        ])
        .output()
        .expect("run clean-reset-arena-db.sh mixed-case check");
    assert_eq!(mixed.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&mixed.stderr).contains("Refusing --local"),
        "mixed-case live path should be refused: {}",
        String::from_utf8_lossy(&mixed.stderr)
    );
}

#[tokio::test]
async fn constellation_edits_cannot_mutate_an_online_run() {
    use arena_core::constellation::run::{Action, Edit};

    let app = build_router(test_state("", "", PathBuf::new(), false));
    let (_, cookie, _) = send_json(
        &app,
        "POST",
        "/api/auth/guest",
        None,
        Some(json!({"username": "LocalCheck"})),
    )
    .await;
    let cookie = cookie.as_deref().unwrap();
    let (status, _, started) = send_json(
        &app,
        "POST",
        "/api/run/start",
        Some(cookie),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let run = &started["run"];
    let (status, _, _) = send_json(
        &app,
        "POST",
        "/api/run/action",
        Some(cookie),
        Some(json!({
            "runId": run["id"],
            "expectedRevision": run["revision"],
            "action": Action::Shop(Edit::Buy(0)),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _, current) = send_json(&app, "GET", "/api/run", Some(cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(current["run"], *run);
}
