//! Axum HTTP router, cookie session auth, CSRF protection, per-IP rate limiting,
//! `BASE_PATH` prefix stripping, `/b/:id` OpenGraph replay HTML, and static asset serving.
use crate::{
    AppState,
    db::{BattleRecord, DbError, PlayerInfo, SESSION_TTL_SECS, TelegramPollState, now_unix},
    telegram::DEFAULT_BOT_USERNAME,
};
use arena_core::{
    chains::{shop::ChainShopAction, tower::ChainFight},
    run::{Fight, ResultKind},
    shop::ShopAction,
};
use axum::{
    Extension, Json, Router,
    extract::{ConnectInfo, Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::Mutex as StdMutex,
};
use tower_http::services::ServeDir;

pub const SESSION_COOKIE: &str = "arena_sid";

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub base_path: String,
    pub public_base: String,
    pub public_origin: String,
    pub web_dir: PathBuf,
    pub telegram_bot: String,
    pub telegram_enabled: bool,
    pub cookie_secure: bool,
    pub allow_test_fixtures: bool,
    pub guest_limit_per_hour: usize,
    pub telegram_limit_per_hour: usize,
}

impl ServerConfig {
    pub fn normalized_base(&self) -> String {
        normalize_prefix(&self.base_path)
    }

    pub fn normalized_public_base(&self) -> String {
        normalize_prefix(&self.public_base)
    }
}

fn normalize_prefix(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        String::new()
    } else if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            base_path: String::new(),
            public_base: String::new(),
            public_origin: "https://arena.makscee.ru".into(),
            web_dir: PathBuf::from("target/arena-web-hosted"),
            telegram_bot: DEFAULT_BOT_USERNAME.into(),
            telegram_enabled: false,
            cookie_secure: false,
            allow_test_fixtures: false,
            guest_limit_per_hour: 40,
            telegram_limit_per_hour: 25,
        }
    }
}

pub struct RateLimiter {
    buckets: StdMutex<HashMap<String, VecDeque<i64>>>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self {
            buckets: StdMutex::new(HashMap::new()),
        }
    }
}

const MAX_RATE_LIMIT_BUCKETS: usize = 10_000;

impl RateLimiter {
    pub fn allow(&self, key: &str, max_per_hour: usize, now: i64) -> bool {
        let mut guard = self.buckets.lock().unwrap();
        // Periodically prune expired buckets so memory stays bounded.
        if guard.len() > 256 {
            guard.retain(|_, q| {
                while q.front().is_some_and(|&ts| now - ts >= 3600) {
                    q.pop_front();
                }
                !q.is_empty()
            });
            if guard.len() >= MAX_RATE_LIMIT_BUCKETS && !guard.contains_key(key) {
                return false;
            }
        }
        let q = guard.entry(key.to_owned()).or_default();
        while q.front().is_some_and(|&ts| now - ts >= 3600) {
            q.pop_front();
        }
        if q.len() >= max_per_hour {
            return false;
        }
        q.push_back(now);
        true
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn err_response(err: DbError) -> Response {
    let status = match err {
        DbError::BadRequest(_) => StatusCode::BAD_REQUEST,
        DbError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
        DbError::Conflict(_) => StatusCode::CONFLICT,
        DbError::NotFound(_) => StatusCode::NOT_FOUND,
        DbError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let msg = match err {
        DbError::Internal(ref e) => {
            tracing::error!("internal server error: {e}");
            "Internal server error.".to_owned()
        }
        other => other.to_string(),
    };
    (status, Json(ErrorBody { error: msg })).into_response()
}

fn is_trusted_proxy_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                // Tailscale CGNAT range 100.64.0.0/10
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64)
        }
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
    let trusted_proxy = peer.is_none_or(|addr| is_trusted_proxy_ip(addr.ip()));
    if trusted_proxy {
        // Prefer rightmost valid IP from X-Forwarded-For (appended by trusted reverse proxy),
        // then X-Real-IP only if it parses as a valid IP address.
        if let Some(val) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
            && let Some(ip) = val
                .rsplit(',')
                .filter_map(|part| part.trim().parse::<IpAddr>().ok())
                .find(|ip| !is_trusted_proxy_ip(*ip))
        {
            return ip.to_string();
        }
        if let Some(val) = headers.get("x-real-ip").and_then(|v| v.to_str().ok())
            && let Ok(ip) = val.trim().parse::<IpAddr>()
        {
            return ip.to_string();
        }
    }
    peer.map_or_else(|| "local".into(), |a| a.ip().to_string())
}

fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for val in headers.get_all(header::COOKIE) {
        let Ok(s) = val.to_str() else { continue };
        for part in s.split(';') {
            let part = part.trim();
            if let Some((k, v)) = part.split_once('=')
                && k.trim() == name
            {
                return Some(v.trim().to_owned());
            }
        }
    }
    None
}

fn is_secure_request(headers: &HeaderMap, cfg: &ServerConfig) -> bool {
    cfg.cookie_secure
        || headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.eq_ignore_ascii_case("https"))
}

fn build_session_cookie(token: &str, secure: bool) -> HeaderValue {
    let mut s = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_TTL_SECS}"
    );
    if secure {
        s.push_str("; Secure");
    }
    HeaderValue::from_str(&s).expect("valid set-cookie")
}

fn build_clear_cookie(secure: bool) -> HeaderValue {
    let mut s = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    if secure {
        s.push_str("; Secure");
    }
    HeaderValue::from_str(&s).expect("valid clear-cookie")
}

/// Reject cross-site form POSTs: state-changing API calls must send JSON.
fn check_json_csrf(headers: &HeaderMap) -> Result<(), Response> {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !ct.to_ascii_lowercase().starts_with("application/json") {
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Json(ErrorBody {
                error: "Content-Type must be application/json.".into(),
            }),
        )
            .into_response());
    }
    Ok(())
}

async fn resolve_authed(state: &AppState, headers: &HeaderMap) -> Result<Option<PlayerInfo>, DbError> {
    let Some(token) = extract_cookie(headers, SESSION_COOKIE) else {
        return Ok(None);
    };
    let mut db = state.db.lock().await;
    db.resolve_session(&token, now_unix())
}

async fn require_authed(state: &AppState, headers: &HeaderMap) -> Result<PlayerInfo, Response> {
    match resolve_authed(state, headers).await {
        Ok(Some(p)) => Ok(p),
        Ok(None) => Err(err_response(DbError::Unauthorized(
            "Choose a username or log in first.".into(),
        ))),
        Err(e) => Err(err_response(e)),
    }
}

pub fn build_router(state: AppState) -> Router {
    let assets_dir = state.config.web_dir.join("assets");
    let music_dir = state.config.web_dir.join("music");

    let api = Router::new()
        .route("/health", get(health))
        .route("/me", get(get_me))
        .route("/tower", get(get_tower))
        .route("/auth/guest", post(post_guest))
        .route("/auth/rename", post(post_rename))
        .route("/auth/logout", post(post_logout))
        .route("/auth/telegram/start", post(post_telegram_start))
        .route("/auth/telegram/poll", post(post_telegram_poll))
        .route("/auth/telegram/cancel", post(post_telegram_cancel))
        .route("/run", get(get_run))
        .route("/run/start", post(post_run_start))
        .route("/run/action", post(post_run_action))
        .route("/run/battle", post(post_run_battle))
        .route("/run/settle", post(post_run_settle))
        .route("/battles/{id}", get(get_battle))
        .route("/chains/me", get(get_chains_me))
        .route("/chains/run/start", post(post_chains_run_start))
        .route("/chains/run/action", post(post_chains_run_action))
        .route("/chains/run/battle", post(post_chains_run_battle))
        .route("/chains/run/settle", post(post_chains_run_settle))
        .route("/chains/battles/{id}", get(get_chains_battle));

    let base_prefix = state.config.normalized_base();

    let app = Router::new()
        .nest("/api", api)
        .route("/", get(serve_index))
        .route("/index.html", get(serve_index))
        .route("/b/{id}", get(serve_battle_page))
        .route("/c/{id}", get(serve_chains_battle_page))
        .nest_service(
            "/assets",
            tower::ServiceBuilder::new()
                .layer(tower_http::set_header::SetResponseHeaderLayer::if_not_present(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=31536000, immutable"),
                ))
                .service(ServeDir::new(assets_dir)),
        )
        .nest_service(
            "/music",
            tower::ServiceBuilder::new()
                .layer(tower_http::set_header::SetResponseHeaderLayer::if_not_present(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=604800"),
                ))
                .service(ServeDir::new(music_dir)),
        )
        .fallback(get(serve_index))
        .with_state(state);

    if base_prefix.is_empty() {
        app
    } else {
        Router::new()
            .nest(&base_prefix, app.clone())
            .merge(app)
    }
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "ok": true, "service": "arena-server" }))
}

async fn get_me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let player = match resolve_authed(&state, &headers).await {
        Ok(p) => p,
        Err(e) => return err_response(e),
    };
    let db = state.db.lock().await;
    let active_run = match &player {
        Some(p) => match db.get_active_run(&p.id) {
            Ok(r) => r,
            Err(e) => return err_response(e),
        },
        None => None,
    };
    let tower = match db.tower_summary() {
        Ok(t) => t,
        Err(e) => return err_response(e),
    };
    Json(serde_json::json!({
        "player": player,
        "activeRun": active_run,
        "tower": tower,
        "telegram": {
            "enabled": state.config.telegram_enabled,
            "bot": state.config.telegram_bot,
        }
    }))
    .into_response()
}

async fn get_tower(State(state): State<AppState>) -> Response {
    let db = state.db.lock().await;
    match db.tower_summary() {
        Ok(tower) => Json(tower).into_response(),
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
struct GuestRequest {
    username: String,
}

async fn post_guest(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(body): Json<GuestRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    // Never silently replace an existing authenticated guest/Telegram session.
    match resolve_authed(&state, &headers).await {
        Ok(Some(_)) => {
            return err_response(DbError::Conflict(
                "Already signed in — log out first to create a new account.".into(),
            ));
        }
        Ok(None) => {}
        Err(e) => return err_response(e),
    }
    let now = now_unix();
    let ip = client_ip(&headers, peer.map(|Extension(ConnectInfo(a))| a));
    if !state
        .limiter
        .allow(&format!("guest:{ip}"), state.config.guest_limit_per_hour, now)
    {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ErrorBody {
                error: "Too many signups from this address. Try again later.".into(),
            }),
        )
            .into_response();
    }
    let mut db = state.db.lock().await;
    match db.create_guest_and_session(&body.username, now) {
        Ok((player, token)) => {
            let mut resp = Json(serde_json::json!({ "player": player })).into_response();
            resp.headers_mut().append(
                header::SET_COOKIE,
                build_session_cookie(&token, is_secure_request(&headers, &state.config)),
            );
            resp
        }
        Err(e) => err_response(e),
    }
}

async fn post_rename(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<GuestRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.rename_player(&player.id, &body.username, now_unix()) {
        Ok(updated) => Json(serde_json::json!({ "player": updated })).into_response(),
        Err(e) => err_response(e),
    }
}

async fn post_logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    if let Some(token) = extract_cookie(&headers, SESSION_COOKIE) {
        let mut db = state.db.lock().await;
        if let Err(e) = db.delete_session(&token) {
            return err_response(e);
        }
    }
    let mut resp = Json(serde_json::json!({ "ok": true })).into_response();
    resp.headers_mut().append(
        header::SET_COOKIE,
        build_clear_cookie(is_secure_request(&headers, &state.config)),
    );
    resp
}

async fn post_telegram_start(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    if !state.config.telegram_enabled {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ErrorBody {
                error: "Telegram login is not enabled on this server.".into(),
            }),
        )
            .into_response();
    }
    let now = now_unix();
    let ip = client_ip(&headers, peer.map(|Extension(ConnectInfo(a))| a));
    if !state.limiter.allow(
        &format!("tg:{ip}"),
        state.config.telegram_limit_per_hour,
        now,
    ) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ErrorBody {
                error: "Too many Telegram login attempts. Try again in a few minutes.".into(),
            }),
        )
            .into_response();
    }
    let current = match resolve_authed(&state, &headers).await {
        Ok(p) => p,
        Err(e) => return err_response(e),
    };
    let mut db = state.db.lock().await;
    match db.create_telegram_code(current.as_ref().map(|p| p.id.as_str()), now) {
        Ok((code, poll_secret, expires_at)) => Json(serde_json::json!({
            "code": code,
            "pollSecret": poll_secret,
            "url": format!("https://t.me/{}?start={code}", state.config.telegram_bot),
            "bot": state.config.telegram_bot,
            "expiresAt": expires_at,
            "mode": if current.is_some() { "link" } else { "login" }
        }))
        .into_response(),
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TelegramPollRequest {
    code: String,
    poll_secret: String,
}

async fn post_telegram_poll(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TelegramPollRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    if !state.config.telegram_enabled {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ErrorBody {
                error: "Telegram login is not enabled on this server.".into(),
            }),
        )
            .into_response();
    }
    let current = match resolve_authed(&state, &headers).await {
        Ok(p) => p,
        Err(e) => return err_response(e),
    };
    let mut db = state.db.lock().await;
    match db.poll_telegram_code(
        &body.code,
        &body.poll_secret,
        current.as_ref().map(|p| p.id.as_str()),
        now_unix(),
    ) {
        Ok(TelegramPollState::Waiting) => {
            Json(serde_json::json!({ "status": "waiting" })).into_response()
        }
        Ok(TelegramPollState::Declined) => {
            Json(serde_json::json!({ "status": "declined" })).into_response()
        }
        Ok(TelegramPollState::Expired) => {
            Json(serde_json::json!({ "status": "expired" })).into_response()
        }
        Ok(TelegramPollState::Ready(player, token)) => {
            let mut resp = Json(serde_json::json!({
                "status": "ready",
                "player": player,
            }))
            .into_response();
            resp.headers_mut().append(
                header::SET_COOKIE,
                build_session_cookie(&token, is_secure_request(&headers, &state.config)),
            );
            resp
        }
        Err(e) => err_response(e),
    }
}

async fn post_telegram_cancel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TelegramPollRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let current = match resolve_authed(&state, &headers).await {
        Ok(p) => p,
        Err(e) => return err_response(e),
    };
    let mut db = state.db.lock().await;
    match db.cancel_telegram_code(
        &body.code,
        &body.poll_secret,
        current.as_ref().map(|p| p.id.as_str()),
    ) {
        Ok(cancelled) => Json(serde_json::json!({ "ok": true, "cancelled": cancelled })).into_response(),
        Err(e) => err_response(e),
    }
}

async fn get_run(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let db = state.db.lock().await;
    let run = match db.get_active_run(&player.id) {
        Ok(r) => r,
        Err(e) => return err_response(e),
    };
    let tower = match db.tower_summary() {
        Ok(t) => t,
        Err(e) => return err_response(e),
    };
    Json(serde_json::json!({
        "run": run,
        "tower": tower,
    }))
    .into_response()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StartRunRequest {
    #[serde(default)]
    force_new: bool,
    #[serde(default)]
    expected_run_id: Option<String>,
    #[serde(default)]
    expected_revision: Option<u64>,
}

async fn post_run_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<StartRunRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.start_or_resume_run(
        &player.id,
        body.force_new,
        body.expected_run_id.as_deref(),
        body.expected_revision,
        now_unix(),
    ) {
        Ok(run) => match db.tower_summary() {
            Ok(tower) => Json(serde_json::json!({ "run": run, "tower": tower })).into_response(),
            Err(e) => err_response(e),
        },
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunActionRequest {
    run_id: String,
    expected_revision: u64,
    action: ShopAction,
}

async fn post_run_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RunActionRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.apply_shop_action(
        &player.id,
        &body.run_id,
        body.expected_revision,
        body.action,
        now_unix(),
    ) {
        Ok(run) => Json(serde_json::json!({ "run": run })).into_response(),
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BattleRequest {
    run_id: String,
    expected_revision: u64,
    kind: Fight,
}

async fn post_run_battle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BattleRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.submit_battle(
        &player,
        &body.run_id,
        body.expected_revision,
        body.kind,
        now_unix(),
    ) {
        Ok((run, tower)) => {
            Json(serde_json::json!({ "run": run, "tower": tower })).into_response()
        }
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettleRequest {
    run_id: String,
    expected_revision: u64,
    battle_id: String,
}

async fn post_run_settle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SettleRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.settle_battle(
        &player,
        &body.run_id,
        body.expected_revision,
        &body.battle_id,
        now_unix(),
    ) {
        Ok((run, tower)) => Json(serde_json::json!({ "run": run, "tower": tower })).into_response(),
        Err(e) => err_response(e),
    }
}

async fn get_battle(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let db = state.db.lock().await;
    match db.get_battle(&id) {
        Ok(Some(battle)) => Json(battle).into_response(),
        Ok(None) => err_response(DbError::NotFound("Battle replay not found.".into())),
        Err(e) => err_response(e),
    }
}

fn read_index_html(cfg: &ServerConfig) -> Result<String, Response> {
    let path = cfg.web_dir.join("index.html");
    let raw = std::fs::read_to_string(&path).map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Html(
                "<!doctype html><html><body style=\"background:#090909;color:#dadad9;font-family:monospace;padding:32px\">\
                 <h2>Arena of Ideas web build not found</h2>\
                 <p>Run <code>./game/build-web.sh</code> first.</p>\
                 </body></html>",
            ),
        )
            .into_response()
    })?;
    Ok(raw.replace("__PUBLIC_BASE__", &cfg.normalized_public_base()))
}

async fn serve_index(State(state): State<AppState>, method: Method) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let html = match read_index_html(&state.config) {
        Ok(h) => h,
        Err(r) => return r,
    };
    let mut resp = Html(html).into_response();
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, must-revalidate"),
    );
    resp
}

async fn serve_battle_page(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let html = match read_index_html(&state.config) {
        Ok(h) => h,
        Err(r) => return r,
    };
    let battle = {
        let db = state.db.lock().await;
        db.get_battle(&id).ok().flatten()
    };
    let patched = match battle {
        Some(ref b) => inject_battle_og(
            &html,
            b,
            &state.config.public_origin,
            &state.config.normalized_public_base(),
        ),
        None => html,
    };
    let mut resp = Html(patched).into_response();
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, must-revalidate"),
    );
    resp
}

fn escape_html_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn inject_battle_og(
    html: &str,
    b: &BattleRecord,
    public_origin: &str,
    public_base: &str,
) -> String {
    let kind = match b.fight_kind {
        Fight::Climb => "Climb",
        Fight::Boss => "Boss Battle",
        Fight::Champion => "Final Battle",
    };
    let verdict = match b.outcome {
        ResultKind::Win => format!("{} won", b.left_name),
        ResultKind::Loss => format!("{} won", b.right_name),
        ResultKind::Draw => "Draw".into(),
        ResultKind::Stalled => "Stalled".into(),
    };
    let title = escape_html_attr(&format!(
        "Arena of Ideas · {} vs {} (Floor {} {})",
        b.left_name, b.right_name, b.floor, kind
    ));
    let desc = escape_html_attr(&format!(
        "{verdict} in {} turns — watch the full battle replay in your browser.",
        b.turns
    ));
    let url = escape_html_attr(&format!(
        "{}{}/b/{}",
        public_origin.trim_end_matches('/'),
        public_base,
        b.id
    ));
    let tags = format!(
        "<title>{title}</title>\n\
         <meta property=\"og:title\" content=\"{title}\">\n\
         <meta property=\"og:description\" content=\"{desc}\">\n\
         <meta property=\"og:url\" content=\"{url}\">\n\
         <meta name=\"twitter:title\" content=\"{title}\">\n\
         <meta name=\"twitter:description\" content=\"{desc}\">"
    );
    if let Some(start) = html.find("<!-- ARENA_OG_START -->")
        && let Some(end) = html.find("<!-- ARENA_OG_END -->")
    {
        let mut out = String::with_capacity(html.len() + tags.len());
        out.push_str(&html[..start]);
        out.push_str(&tags);
        out.push_str(&html[end + "<!-- ARENA_OG_END -->".len()..]);
        return out;
    }
    html.replacen("</head>", &format!("{tags}\n</head>"), 1)
}

// --- Ability Chains API endpoints (`makscee/games#154`, `#161`) ---

async fn get_chains_me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let player = match resolve_authed(&state, &headers).await {
        Ok(p) => p,
        Err(e) => return err_response(e),
    };
    let db = state.db.lock().await;
    let tower = match db.chain_tower_summary() {
        Ok(t) => t,
        Err(e) => return err_response(e),
    };
    let active_run = match player {
        Some(ref p) => match db.get_active_chain_run(&p.id) {
            Ok(r) => r,
            Err(e) => return err_response(e),
        },
        None => None,
    };
    Json(serde_json::json!({
        "player": player,
        "activeRun": active_run,
        "tower": tower,
        "allowTestFixtures": state.config.allow_test_fixtures,
    }))
    .into_response()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ChainsStartRunRequest {
    #[serde(default)]
    force_new: bool,
    #[serde(default)]
    fixture: Option<String>,
}

async fn post_chains_run_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ChainsStartRunRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let walk_fixture = match body.fixture.as_deref() {
        None | Some("") => false,
        Some("walk") => {
            if !state.config.allow_test_fixtures {
                return err_response(DbError::BadRequest(
                    "Verification fixtures are disabled on this server.".into(),
                ));
            }
            true
        }
        Some(other) => {
            return err_response(DbError::BadRequest(format!(
                "Unknown verification fixture: {other}"
            )));
        }
    };
    let mut db = state.db.lock().await;
    match db.start_or_resume_chain_run(&player.id, body.force_new, walk_fixture, now_unix()) {
        Ok(run) => match db.chain_tower_summary() {
            Ok(tower) => Json(serde_json::json!({ "run": run, "tower": tower })).into_response(),
            Err(e) => err_response(e),
        },
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChainsActionRequest {
    run_id: String,
    expected_revision: u64,
    action: ChainShopAction,
}

async fn post_chains_run_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ChainsActionRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.apply_chain_shop_action(
        &player.id,
        &body.run_id,
        body.expected_revision,
        body.action,
        now_unix(),
    ) {
        Ok(run) => Json(serde_json::json!({ "run": run })).into_response(),
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChainsBattleRequest {
    run_id: String,
    expected_revision: u64,
    kind: ChainFight,
}

async fn post_chains_run_battle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ChainsBattleRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.submit_chain_battle(
        &player,
        &body.run_id,
        body.expected_revision,
        body.kind,
        now_unix(),
    ) {
        Ok((run, tower)) => {
            Json(serde_json::json!({ "run": run, "tower": tower })).into_response()
        }
        Err(e) => err_response(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChainsSettleRequest {
    run_id: String,
    expected_revision: u64,
    battle_id: String,
}

async fn post_chains_run_settle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ChainsSettleRequest>,
) -> Response {
    if let Err(r) = check_json_csrf(&headers) {
        return r;
    }
    let player = match require_authed(&state, &headers).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let mut db = state.db.lock().await;
    match db.settle_chain_battle(
        &player,
        &body.run_id,
        body.expected_revision,
        &body.battle_id,
        now_unix(),
    ) {
        Ok((run, tower)) => {
            Json(serde_json::json!({ "run": run, "tower": tower })).into_response()
        }
        Err(e) => err_response(e),
    }
}

async fn get_chains_battle(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let db = state.db.lock().await;
    match db.get_chain_battle(&id) {
        Ok(Some(battle)) => Json(battle).into_response(),
        Ok(None) => err_response(DbError::NotFound("Battle replay not found.".into())),
        Err(e) => err_response(e),
    }
}

async fn serve_chains_battle_page(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let html = match read_index_html(&state.config) {
        Ok(h) => h,
        Err(r) => return r,
    };
    let battle = {
        let db = state.db.lock().await;
        db.get_chain_battle(&id).ok().flatten()
    };
    let patched = match battle {
        Some(ref b) => {
            let title = escape_html_attr(&format!(
                "Arena of Ideas · {} vs {} (Floor {} Ability Chains)",
                b.left_name, b.right_name, b.floor
            ));
            let desc = escape_html_attr(&format!(
                "Ability Chains battle replay ({} turns, {} causal events).",
                b.turns,
                b.causal_trace.len()
            ));
            let tags = format!(
                "<title>{title}</title>\n\
                 <meta property=\"og:title\" content=\"{title}\">\n\
                 <meta property=\"og:description\" content=\"{desc}\">"
            );
            if let Some(start) = html.find("<!-- ARENA_OG_START -->")
                && let Some(end) = html.find("<!-- ARENA_OG_END -->")
            {
                let mut out = String::with_capacity(html.len() + tags.len());
                out.push_str(&html[..start]);
                out.push_str(&tags);
                out.push_str(&html[end + "<!-- ARENA_OG_END -->".len()..]);
                out
            } else {
                html.replacen("</head>", &format!("{tags}\n</head>"), 1)
            }
        }
        None => html,
    };
    let mut resp = Html(patched).into_response();
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, must-revalidate"),
    );
    resp
}
