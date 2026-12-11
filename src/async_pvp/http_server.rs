//! Lightweight synchronous HTTP+JSON server (`tiny_http`) exposing [`AsyncPvpService`].
//!
//! Endpoints:
//! - `GET  /health`
//! - `GET  /champion` (`?day_key=YYYY-MM-DD&pool_version=...` or `?champion_id=...`)
//! - `POST /ghosts`
//! - `GET  /ghosts?round=R[&pool_version=...][&cards=N][&exclude_player=...][&exclude_run=...][&seed=S]`
//! - `POST /crown`
//! - `GET  /contenders` (`?day_key=YYYY-MM-DD[&pool_version=...]`)
//! - `POST /admin/coronate`

use std::collections::HashMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

use super::protocol::{
    AsyncPvpError, CoronationRequest, CrownSubmitRequest, ErrorBody, SubmitGhostRequest,
};
use super::store::AsyncPvpService;

/// Default local dev bind address (safely outside reserved m1 ports `8791–8797`).
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8788";

const MAX_BODY_BYTES: usize = 256 * 1024;

/// Running background HTTP server handle (cleanly stoppable for tests and local tools).
pub struct AsyncPvpServerHandle {
    addr: SocketAddr,
    server: Arc<Server>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AsyncPvpServerHandle {
    /// Spawns the Async PvP HTTP server on `bind_addr` (e.g. `"127.0.0.1:0"` or `"127.0.0.1:8788"`).
    pub fn spawn(bind_addr: &str, service: Arc<AsyncPvpService>) -> Result<Self, AsyncPvpError> {
        let server = Server::http(bind_addr)
            .map_err(|e| AsyncPvpError::Transport(format!("bind {bind_addr}: {e}")))?;
        let addr = server
            .server_addr()
            .to_ip()
            .ok_or_else(|| AsyncPvpError::Transport("server has no IP socket addr".into()))?;
        let server = Arc::new(server);
        let stop = Arc::new(AtomicBool::new(false));

        let srv_clone = Arc::clone(&server);
        let stop_clone = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            serve_loop(&srv_clone, &service, &stop_clone);
        });

        Ok(Self {
            addr,
            server,
            stop,
            thread: Some(thread),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Gracefully stops the listener thread and waits for it to exit.
    pub fn shutdown(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.server.unblock();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for AsyncPvpServerHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

/// Runs the HTTP server in the foreground until interrupted.
pub fn serve_blocking(bind_addr: &str, service: Arc<AsyncPvpService>) -> Result<(), AsyncPvpError> {
    let server = Server::http(bind_addr)
        .map_err(|e| AsyncPvpError::Transport(format!("bind {bind_addr}: {e}")))?;
    let stop = AtomicBool::new(false);
    serve_loop(&server, &service, &stop);
    Ok(())
}

fn serve_loop(server: &Server, service: &AsyncPvpService, stop: &AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        match server.recv() {
            Ok(req) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                handle_request(req, service);
            }
            Err(_) => break,
        }
    }
}

fn handle_request(mut req: Request, service: &AsyncPvpService) {
    let method = req.method().clone();
    let raw_url = req.url().to_string();
    let (path, query_str) = match raw_url.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (raw_url.as_str(), None),
    };
    let path = path.trim_end_matches('/');
    let path = if path.is_empty() { "/" } else { path };

    if method == Method::Options {
        let _ = req.respond(cors_empty_response(204));
        return;
    }

    let query = query_str.map(parse_query).unwrap_or_default();

    let result: Result<(u16, String), AsyncPvpError> = match (&method, path) {
        (Method::Get, "/health") => service.health().and_then(|v| ok_json(200, &v)),
        (Method::Get, "/champion") => {
            let day_key = query.get("day_key").map(String::as_str);
            let pool_version = query.get("pool_version").map(String::as_str);
            let champion_id = query.get("champion_id").map(String::as_str);
            service
                .get_champion(day_key, pool_version, champion_id)
                .and_then(|v| ok_json(200, &v))
        }
        (Method::Post, "/ghosts") => read_json_body::<SubmitGhostRequest>(&mut req)
            .and_then(|body| service.submit_ghost(body))
            .and_then(|v| ok_json(201, &v)),
        (Method::Get, "/ghosts") => parse_u32_param(&query, "round")
            .and_then(|round| {
                let pool_version = query.get("pool_version").map(String::as_str);
                let target_cards = parse_opt_usize_param(&query, "cards")?;
                let seed = parse_opt_u64_param(&query, "seed")?.unwrap_or(0);
                let exclude_player = query.get("exclude_player").map(String::as_str);
                let exclude_run = query.get("exclude_run").map(String::as_str);
                service.fetch_ghost(
                    round,
                    pool_version,
                    target_cards,
                    exclude_player,
                    exclude_run,
                    seed,
                )
            })
            .and_then(|v| ok_json(200, &v)),
        (Method::Post, "/crown") => read_json_body::<CrownSubmitRequest>(&mut req)
            .and_then(|body| service.submit_crown(body))
            .and_then(|v| ok_json(200, &v)),
        (Method::Get, "/contenders") => {
            let day_key = query.get("day_key").map(String::as_str);
            let pool_version = query.get("pool_version").map(String::as_str);
            service
                .get_contenders(day_key, pool_version)
                .and_then(|v| ok_json(200, &v))
        }
        (Method::Post, "/admin/coronate") => read_json_body::<CoronationRequest>(&mut req)
            .and_then(|body| service.coronate(body))
            .and_then(|v| ok_json(200, &v)),
        (_, "/health" | "/champion" | "/ghosts" | "/crown" | "/contenders" | "/admin/coronate") => {
            let _ = req.respond(json_response(
                405,
                serde_json::to_string(&ErrorBody {
                    error: format!("method {method} not allowed on {path}"),
                })
                .unwrap_or_else(|_| r#"{"error":"method not allowed"}"#.into()),
            ));
            return;
        }
        _ => Err(AsyncPvpError::NotFound(format!("route {method} {path}"))),
    };

    match result {
        Ok((status, body)) => {
            let _ = req.respond(json_response(status, body));
        }
        Err(err) => {
            let status = error_status_code(&err);
            let body = serde_json::to_string(&ErrorBody {
                error: err.to_string(),
            })
            .unwrap_or_else(|_| r#"{"error":"internal error"}"#.into());
            let _ = req.respond(json_response(status, body));
        }
    }
}

fn error_status_code(err: &AsyncPvpError) -> u16 {
    match err {
        AsyncPvpError::InvalidRound { .. }
        | AsyncPvpError::EmptyBoard
        | AsyncPvpError::EmptyPoolVersion
        | AsyncPvpError::UnknownPoolVersion(_)
        | AsyncPvpError::UnknownCard(_)
        | AsyncPvpError::TokenCardDisallowed(_)
        | AsyncPvpError::CardTierLocked { .. }
        | AsyncPvpError::PoolVersionMismatch { .. }
        | AsyncPvpError::InvalidDayKey(_)
        | AsyncPvpError::ChampionMismatch { .. }
        | AsyncPvpError::BadRequest(_) => 400,
        AsyncPvpError::NotFound(_) => 404,
        AsyncPvpError::Storage(_) | AsyncPvpError::Transport(_) => 500,
    }
}

fn ok_json<T: Serialize>(status: u16, value: &T) -> Result<(u16, String), AsyncPvpError> {
    let body = serde_json::to_string(value)
        .map_err(|e| AsyncPvpError::Storage(format!("serialize response: {e}")))?;
    Ok((status, body))
}

fn read_json_body<T: DeserializeOwned>(req: &mut Request) -> Result<T, AsyncPvpError> {
    let mut buf = Vec::new();
    req.as_reader()
        .take((MAX_BODY_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| AsyncPvpError::BadRequest(format!("read request body: {e}")))?;
    if buf.len() > MAX_BODY_BYTES {
        return Err(AsyncPvpError::BadRequest("request body too large".into()));
    }
    serde_json::from_slice(&buf)
        .map_err(|e| AsyncPvpError::BadRequest(format!("invalid JSON body: {e}")))
}

fn json_response(status: u16, body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut resp = Response::from_string(body).with_status_code(StatusCode(status));
    if let Ok(h) = Header::from_bytes("Content-Type", "application/json; charset=utf-8") {
        resp.add_header(h);
    }
    add_cors_headers(&mut resp);
    resp
}

fn cors_empty_response(status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut resp = Response::from_string(String::new()).with_status_code(StatusCode(status));
    add_cors_headers(&mut resp);
    resp
}

fn add_cors_headers<R: std::io::Read>(resp: &mut Response<R>) {
    for (k, v) in [
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Methods", "GET, POST, OPTIONS"),
        ("Access-Control-Allow-Headers", "Content-Type"),
    ] {
        if let Ok(h) = Header::from_bytes(k, v) {
            resp.add_header(h);
        }
    }
}

fn parse_u32_param(query: &HashMap<String, String>, name: &str) -> Result<u32, AsyncPvpError> {
    let raw = query
        .get(name)
        .ok_or_else(|| AsyncPvpError::BadRequest(format!("missing query param '{name}'")))?;
    raw.parse::<u32>()
        .map_err(|_| AsyncPvpError::BadRequest(format!("invalid integer for '{name}': '{raw}'")))
}

fn parse_opt_usize_param(
    query: &HashMap<String, String>,
    name: &str,
) -> Result<Option<usize>, AsyncPvpError> {
    match query.get(name) {
        None => Ok(None),
        Some(raw) => raw.parse::<usize>().map(Some).map_err(|_| {
            AsyncPvpError::BadRequest(format!("invalid integer for '{name}': '{raw}'"))
        }),
    }
}

fn parse_opt_u64_param(
    query: &HashMap<String, String>,
    name: &str,
) -> Result<Option<u64>, AsyncPvpError> {
    match query.get(name) {
        None => Ok(None),
        Some(raw) => raw.parse::<u64>().map(Some).map_err(|_| {
            AsyncPvpError::BadRequest(format!("invalid integer for '{name}': '{raw}'"))
        }),
    }
}

fn parse_query(qs: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in qs.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (percent_decode(k), percent_decode(v)),
            None => (percent_decode(pair), String::new()),
        };
        map.insert(k, v);
    }
    map
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
