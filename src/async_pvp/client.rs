//! Client transport (`AsyncArenaClient`) for Arena of Ideas Pure Mode Async PvP.
//!
//! Talks to the Rust HTTP+SQLite Async PvP server when configured and reachable, and
//! transparently falls back to an in-memory deterministic local engine (seeded R1–R11 bot ghosts,
//! locked 24h Daily Champion, and local Contender Pool) when offline or unconfigured.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::battle::PureConfig;
use crate::run::CardCatalog;

use super::protocol::{
    AsyncPvpError, ChampionResponse, ContendersResponse, CoronationRequest, CoronationResponse,
    CrownSubmitRequest, CrownSubmitResponse, ErrorBody, FetchGhostResponse, HealthResponse,
    PinnedRunContext, SubmitGhostRequest, SubmitGhostResponse,
};
use super::store::{AsyncPvpService, ClockFn};

/// Indicates how the client served its most recent call (useful for subtle HUD badges in Slice 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    Online,
    OfflineFallback,
    OfflineOnly,
}

impl TransportMode {
    fn to_u8(self) -> u8 {
        match self {
            TransportMode::Online => 0,
            TransportMode::OfflineFallback => 1,
            TransportMode::OfflineOnly => 2,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => TransportMode::Online,
            1 => TransportMode::OfflineFallback,
            _ => TransportMode::OfflineOnly,
        }
    }
}

enum RemoteCall<T> {
    Ok(T),
    /// Server reached and returned a 4xx domain/validation error — never silently swallow.
    ClientError(AsyncPvpError),
    /// Server unconfigured, unreachable, timed out, or returned 5xx — fall back to offline engine.
    Unreachable,
}

/// Ergonomic Async PvP client usable by Bevy (Slice 6), CLI tools, and tests.
pub struct AsyncArenaClient {
    base_url: Option<String>,
    agent: ureq::Agent,
    offline: AsyncPvpService,
    last_mode: AtomicU8,
}

impl AsyncArenaClient {
    /// Pure offline client: never makes network calls, immediately uses deterministic local bot
    /// ghosts, locked Daily Champion, and local Contender Pool.
    pub fn offline(catalog: CardCatalog) -> Result<Self, AsyncPvpError> {
        let offline = AsyncPvpService::open_in_memory(catalog)?;
        Ok(Self {
            base_url: None,
            agent: build_agent(Duration::from_secs(2)),
            offline,
            last_mode: AtomicU8::new(TransportMode::OfflineOnly.to_u8()),
        })
    }

    /// Online client targeting `base_url` (e.g. `"http://127.0.0.1:8788"`) with transparent
    /// deterministic offline fallback whenever the server is unreachable.
    pub fn online_with_fallback(
        base_url: impl Into<String>,
        catalog: CardCatalog,
    ) -> Result<Self, AsyncPvpError> {
        let offline = AsyncPvpService::open_in_memory(catalog)?;
        let trimmed = base_url.into().trim().trim_end_matches('/').to_string();
        let (base_url, initial_mode) = if trimmed.is_empty() {
            (None, TransportMode::OfflineOnly)
        } else {
            (Some(trimmed), TransportMode::Online)
        };
        Ok(Self {
            base_url,
            agent: build_agent(Duration::from_secs(2)),
            offline,
            last_mode: AtomicU8::new(initial_mode.to_u8()),
        })
    }

    /// Reads `ARENA_PVP_URL` from the environment: online with fallback if set, else pure offline.
    pub fn from_env(catalog: CardCatalog) -> Result<Self, AsyncPvpError> {
        match std::env::var("ARENA_PVP_URL") {
            Ok(url) if !url.trim().is_empty() => Self::online_with_fallback(url, catalog),
            _ => Self::offline(catalog),
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.agent = build_agent(timeout);
        self
    }

    pub fn with_config(mut self, config: PureConfig) -> Self {
        self.offline = self.offline.with_config(config);
        self
    }

    pub fn with_clock(mut self, clock: ClockFn) -> Self {
        self.offline = self.offline.with_clock(clock);
        self
    }

    pub fn with_fixed_day(mut self, day_key: impl Into<String>) -> Result<Self, AsyncPvpError> {
        self.offline = self.offline.with_fixed_day(day_key)?;
        Ok(self)
    }

    pub fn base_url(&self) -> Option<&str> {
        self.base_url.as_deref()
    }

    pub fn last_transport(&self) -> TransportMode {
        TransportMode::from_u8(self.last_mode.load(Ordering::Relaxed))
    }

    fn set_mode(&self, mode: TransportMode) {
        self.last_mode.store(mode.to_u8(), Ordering::Relaxed);
    }

    /// Probes `GET /health` without falling back (returns `Ok` only when the remote server answers).
    pub fn check_remote_health(&self) -> Result<HealthResponse, AsyncPvpError> {
        let Some(ref base) = self.base_url else {
            return Err(AsyncPvpError::Transport(
                "client configured offline-only".into(),
            ));
        };
        match self.remote_get::<HealthResponse>(&format!("{base}/health")) {
            RemoteCall::Ok(h) => {
                self.set_mode(TransportMode::Online);
                Ok(h)
            }
            RemoteCall::ClientError(e) => Err(e),
            RemoteCall::Unreachable => {
                self.set_mode(TransportMode::OfflineFallback);
                Err(AsyncPvpError::Transport(format!(
                    "server unreachable at {base}"
                )))
            }
        }
    }

    /// Fetches and pins Today's locked 24h Daily Champion at Round 1 so the run never switches
    /// Champion mid-run even across a UTC midnight boundary.
    pub fn start_run_pinned(
        &self,
        run_id: impl Into<String>,
    ) -> Result<PinnedRunContext, AsyncPvpError> {
        let resp = self.get_champion(None, None)?;
        Ok(PinnedRunContext {
            run_id: run_id.into(),
            day_key: resp.champion.day_key.clone(),
            champion_id: resp.champion.champion_id.clone(),
            champion: resp.champion,
        })
    }

    /// Fetches Today's locked Daily Champion (or a specific pinned `day_key` / `champion_id`).
    pub fn get_champion(
        &self,
        day_key: Option<&str>,
        champion_id: Option<&str>,
    ) -> Result<ChampionResponse, AsyncPvpError> {
        if let Some(ref base) = self.base_url {
            let mut url = format!("{base}/champion");
            let mut sep = '?';
            if let Some(dk) = day_key {
                url.push(sep);
                url.push_str("day_key=");
                url.push_str(&percent_encode(dk));
                sep = '&';
            }
            if let Some(cid) = champion_id {
                url.push(sep);
                url.push_str("champion_id=");
                url.push_str(&percent_encode(cid));
            }
            match self.remote_get::<ChampionResponse>(&url) {
                RemoteCall::Ok(v) => {
                    self.set_mode(TransportMode::Online);
                    return Ok(v);
                }
                RemoteCall::ClientError(e) => return Err(e),
                RemoteCall::Unreachable => self.set_mode(TransportMode::OfflineFallback),
            }
        } else {
            self.set_mode(TransportMode::OfflineOnly);
        }
        self.offline.get_champion(day_key, champion_id)
    }

    /// Submits a player's Round 1–11 board snapshot into the blind same-round ghost pool.
    pub fn submit_ghost(
        &self,
        req: SubmitGhostRequest,
    ) -> Result<SubmitGhostResponse, AsyncPvpError> {
        if let Some(ref base) = self.base_url {
            match self.remote_post::<_, SubmitGhostResponse>(&format!("{base}/ghosts"), &req) {
                RemoteCall::Ok(v) => {
                    self.set_mode(TransportMode::Online);
                    return Ok(v);
                }
                RemoteCall::ClientError(e) => return Err(e),
                RemoteCall::Unreachable => self.set_mode(TransportMode::OfflineFallback),
            }
        } else {
            self.set_mode(TransportMode::OfflineOnly);
        }
        self.offline.submit_ghost(req)
    }

    /// Fetches a blind same-round opponent ghost for Round `1..=11` matching Round and Tier Budget.
    pub fn fetch_ghost(
        &self,
        round: u32,
        target_budget: Option<u32>,
        exclude_player: Option<&str>,
        exclude_run: Option<&str>,
        seed: u64,
    ) -> Result<FetchGhostResponse, AsyncPvpError> {
        if let Some(ref base) = self.base_url {
            let mut url = format!("{base}/ghosts?round={round}&seed={seed}");
            if let Some(b) = target_budget {
                url.push_str(&format!("&budget={b}"));
            }
            if let Some(p) = exclude_player {
                url.push_str("&exclude_player=");
                url.push_str(&percent_encode(p));
            }
            if let Some(r) = exclude_run {
                url.push_str("&exclude_run=");
                url.push_str(&percent_encode(r));
            }
            match self.remote_get::<FetchGhostResponse>(&url) {
                RemoteCall::Ok(v) => {
                    self.set_mode(TransportMode::Online);
                    return Ok(v);
                }
                RemoteCall::ClientError(e) => return Err(e),
                RemoteCall::Unreachable => self.set_mode(TransportMode::OfflineFallback),
            }
        } else {
            self.set_mode(TransportMode::OfflineOnly);
        }
        self.offline
            .fetch_ghost(round, target_budget, exclude_player, exclude_run, seed)
    }

    /// Submits a Round 12 Crown Fight board for deterministic verification against the run's
    /// pinned Daily Champion and immediate Contender Pool ranking on victory.
    pub fn submit_crown(
        &self,
        req: CrownSubmitRequest,
    ) -> Result<CrownSubmitResponse, AsyncPvpError> {
        if let Some(ref base) = self.base_url {
            match self.remote_post::<_, CrownSubmitResponse>(&format!("{base}/crown"), &req) {
                RemoteCall::Ok(v) => {
                    self.set_mode(TransportMode::Online);
                    return Ok(v);
                }
                RemoteCall::ClientError(e) => return Err(e),
                RemoteCall::Unreachable => self.set_mode(TransportMode::OfflineFallback),
            }
        } else {
            self.set_mode(TransportMode::OfflineOnly);
        }
        self.offline.submit_crown(req)
    }

    /// Fetches whether Today's Champion has been beaten and, once beaten, the live Top 3 Contenders.
    pub fn get_contenders(
        &self,
        day_key: Option<&str>,
    ) -> Result<ContendersResponse, AsyncPvpError> {
        if let Some(ref base) = self.base_url {
            let url = match day_key {
                Some(dk) => format!("{base}/contenders?day_key={}", percent_encode(dk)),
                None => format!("{base}/contenders"),
            };
            match self.remote_get::<ContendersResponse>(&url) {
                RemoteCall::Ok(v) => {
                    self.set_mode(TransportMode::Online);
                    return Ok(v);
                }
                RemoteCall::ClientError(e) => return Err(e),
                RemoteCall::Unreachable => self.set_mode(TransportMode::OfflineFallback),
            }
        } else {
            self.set_mode(TransportMode::OfflineOnly);
        }
        self.offline.get_contenders(day_key)
    }

    /// Triggers deterministic nightly coronation rollover (online or on the offline engine).
    pub fn coronate(&self, req: CoronationRequest) -> Result<CoronationResponse, AsyncPvpError> {
        if let Some(ref base) = self.base_url {
            match self.remote_post::<_, CoronationResponse>(&format!("{base}/admin/coronate"), &req)
            {
                RemoteCall::Ok(v) => {
                    self.set_mode(TransportMode::Online);
                    return Ok(v);
                }
                RemoteCall::ClientError(e) => return Err(e),
                RemoteCall::Unreachable => self.set_mode(TransportMode::OfflineFallback),
            }
        } else {
            self.set_mode(TransportMode::OfflineOnly);
        }
        self.offline.coronate(req)
    }

    fn remote_get<T: DeserializeOwned>(&self, url: &str) -> RemoteCall<T> {
        match self.agent.get(url).call() {
            Ok(resp) => decode_response(resp),
            Err(_) => RemoteCall::Unreachable,
        }
    }

    fn remote_post<B: Serialize, T: DeserializeOwned>(&self, url: &str, body: &B) -> RemoteCall<T> {
        match self.agent.post(url).send_json(body) {
            Ok(resp) => decode_response(resp),
            Err(_) => RemoteCall::Unreachable,
        }
    }
}

fn build_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .into()
}

fn decode_response<T: DeserializeOwned>(
    mut resp: ureq::http::Response<ureq::Body>,
) -> RemoteCall<T> {
    let status = resp.status().as_u16();
    if (200..300).contains(&status) {
        match resp.body_mut().read_json::<T>() {
            Ok(v) => RemoteCall::Ok(v),
            Err(_) => RemoteCall::Unreachable,
        }
    } else if (400..500).contains(&status) {
        let msg = resp
            .body_mut()
            .read_json::<ErrorBody>()
            .map(|e| e.error)
            .unwrap_or_else(|_| format!("HTTP {status}"));
        let err = if status == 404 {
            AsyncPvpError::NotFound(msg)
        } else {
            AsyncPvpError::BadRequest(msg)
        };
        RemoteCall::ClientError(err)
    } else {
        RemoteCall::Unreachable
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
