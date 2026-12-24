use arena_server::{
    AppState,
    db::{Db, now_unix},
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
use std::sync::Arc;
use tokio::sync::Mutex;
use tower::ServiceExt;

fn test_state(base_path: &str, public_base: &str, web_dir: std::path::PathBuf, tg: bool) -> AppState {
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

async fn send_json(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Option<String>, Value) {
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
    let set_cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or("").to_owned());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, set_cookie, val)
}

#[tokio::test]
async fn seeded_10_floor_tower_guest_run_revision_battle_and_mounted_replay_og() {
    let tmp = std::env::temp_dir().join(format!("arena_web_test_{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(
        tmp.join("index.html"),
        "<!doctype html><html><head><!-- ARENA_OG_START --><title>Arena</title><!-- ARENA_OG_END --></head><body>__PUBLIC_BASE__</body></html>",
    )
    .unwrap();

    let state = test_state("/arena-lab", "/arena-lab", tmp.clone(), true);
    let app = build_router(state);

    // 1. Seeded 10-floor tower present on boot (works on mounted prefix too)
    let (st, _, tower) = send_json(&app, "GET", "/arena-lab/api/tower", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tower["height"], 10);
    assert_eq!(tower["crown"]["floor"], 10);
    assert!(!tower["crown"]["team"].as_array().unwrap().is_empty());
    assert!(!tower["activity"].as_array().unwrap().is_empty());

    // 2. CSRF protection rejects plain form POST
    let form_req = Request::builder()
        .method("POST")
        .uri("/api/auth/guest")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("username=Alice"))
        .unwrap();
    let form_resp = app.clone().oneshot(form_req).await.unwrap();
    assert_eq!(form_resp.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // 3. Username validation & duplicate rejection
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

    // 4. Start a run, verify revision concurrency guard, buy a hero, verify persistence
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

    // S4: Stale revision rejected with 409 Conflict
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

    // Valid revision succeeds and increments revision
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
    assert_eq!(bought["run"]["run"]["shop"]["gold"], 2);

    // Replaying rev1 after rev2 committed is rejected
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

    // 5. Submit Floor 1 climb fight against starter Ghost -> pending battle created & shareable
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
    assert_eq!(battle["floor"], 1);
    assert_eq!(battle["leftName"], "Alice");
    assert_eq!(battle["rightName"], "Ghost");

    // S13: Mounted replay URL advertises /arena-lab/b/<id> in og:url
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
    assert!(og_html.contains("Alice vs Ghost"));
    assert!(
        og_html.contains(&format!("https://arena.makscee.ru/arena-lab/b/{battle_id}")),
        "mounted og:url missing prefix: {og_html}"
    );

    // Wrong battleId rejected on settle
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

    // 6. Settle advances to Floor 2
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
    assert!(settled["run"]["pendingBattle"].is_null());
    assert_eq!(settled["run"]["lastFight"]["battleId"], battle_id);

    let _ = std::fs::remove_dir_all(&tmp);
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

    // Start Telegram linking as MaksGuest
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

    // Stranger cannot tap Yes button
    {
        let mut db = state.db.lock().await;
        let tap = answer_tap(&mut db, &stranger, &yes_data, now_unix());
        assert_eq!(tap.text, REPLY_NOT_YOURS);
    }

    // Real owner taps Yes
    {
        let mut db = state.db.lock().await;
        let tap = answer_tap(&mut db, &tg_user, &yes_data, now_unix());
        assert_eq!(tap.text, REPLY_DONE);
    }

    // S3: Second browser holding only the link `code` (wrong pollSecret) gets 401
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        None,
        Some(json!({ "code": code, "pollSecret": "wrong-secret" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // S3: Second browser with right pollSecret but missing initiating guest cookie gets 401 on link
    let (st, _, _) = send_json(
        &app,
        "POST",
        "/api/auth/telegram/poll",
        None,
        Some(json!({ "code": code, "pollSecret": poll_secret })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Initiating browser with both pollSecret and guest cookie succeeds (single-use)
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

    // S6: A second guest trying to link the ALREADY-linked Telegram gets explicit conflict
    // and their guest session is NOT silently swapped into MaksGuest.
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
    // Guest 2 is still SecondGuest
    let (st, _, me2) = send_json(&app, "GET", "/api/me", Some(&guest2_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me2["player"]["username"], "SecondGuest");

    // S7: Server-side cancellation invalidates the challenge immediately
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

    // Decline flow on logged-out login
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

    // S19: Already authenticated session cannot silently create a new guest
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

    // S4: forceNew without expectedRunId & expectedRevision is rejected with 409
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

    // Boss Battle blocked on starter floor 1; Champion fight blocked on floor 1 != summit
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

    let (st, _, _) = send_json(
        &app_default,
        "POST",
        "/api/chains/run/start",
        Some(&cookie),
        Some(json!({ "fixture": "walk" })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::BAD_REQUEST,
        "Walk fixture must be rejected unless allow_test_fixtures is enabled"
    );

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

    // Buy third copy of Caster onto index 1 -> unlocks triple (3/3).
    let (st, _, stacked) = send_json(
        &app,
        "POST",
        "/api/chains/run/action",
        Some(&wcookie),
        Some(json!({
            "runId": run_id,
            "expectedRevision": rev1,
            "action": { "type": "buy", "offer": 0, "stack": 1 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rev2 = stacked["run"]["revision"].as_u64().unwrap();
    assert_eq!(stacked["run"]["run"]["shop"]["team"][1]["triple_ready"], true);

    // Fuse Magic Missile 2 -> Plague 1 retaining Caster's body/condition (left).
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

    // Battle on Floor 1: Magic Missile 2 lethal hit -> Plague infects on impact -> raises Skeleton!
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
        trace.iter().any(|e| e["ability"] == "MagicMissile" && e["lethal_contact"] == true),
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
}
