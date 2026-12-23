use arena_server::{
    AppState,
    db::Db,
    routes::{RateLimiter, ServerConfig, build_router},
    telegram::{DEFAULT_BOT_USERNAME, load_bot_token, run_polling_loop},
};
use std::{net::SocketAddr, path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "arena_server=info,tower_http=info".into()),
        )
        .init();

    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8791);
    let base_path = std::env::var("BASE_PATH").unwrap_or_default();
    let public_base = std::env::var("ARENA_PUBLIC_BASE").unwrap_or_default();
    let public_origin = std::env::var("ARENA_PUBLIC_ORIGIN")
        .unwrap_or_else(|_| "https://arena.makscee.ru".into());
    let db_path = std::env::var("ARENA_DB").unwrap_or_else(|_| "data/arena.db".into());
    let web_dir = PathBuf::from(
        std::env::var("ARENA_WEB_DIR").unwrap_or_else(|_| "target/arena-web-hosted".into()),
    );
    let telegram_bot =
        std::env::var("ARENA_TELEGRAM_BOT").unwrap_or_else(|_| DEFAULT_BOT_USERNAME.into());
    let cookie_secure = std::env::var("ARENA_COOKIE_SECURE")
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let allow_test_fixtures = std::env::var("ARENA_ALLOW_TEST_FIXTURES")
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    let bot_token = load_bot_token();
    let fake_telegram = std::env::var("ARENA_TELEGRAM_FAKE")
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let telegram_enabled = bot_token.is_some() || fake_telegram;

    let db = if db_path == ":memory:" {
        Db::open_in_memory().expect("open in-memory db")
    } else {
        Db::open(&PathBuf::from(&db_path)).expect("open sqlite db")
    };
    let db = Arc::new(Mutex::new(db));

    if let Some(token) = bot_token {
        let db_clone = db.clone();
        tokio::spawn(async move {
            run_polling_loop(db_clone, token).await;
        });
    } else {
        tracing::info!("ARENA_TELEGRAM_BOT_TOKEN / ARENA_TELEGRAM_ENV not set; Telegram bot poller disabled");
    }

    let config = Arc::new(ServerConfig {
        base_path,
        public_base,
        public_origin,
        web_dir,
        telegram_bot,
        telegram_enabled,
        cookie_secure,
        allow_test_fixtures,
        ..ServerConfig::default()
    });
    let state = AppState {
        db,
        config: config.clone(),
        limiter: Arc::new(RateLimiter::default()),
    };

    let app = build_router(state);
    let addr: SocketAddr = format!("{host}:{port}").parse().expect("valid bind address");
    tracing::info!(
        "arena-server listening on http://{addr}{} (web_dir={}, db={}, telegram={})",
        config.normalized_base(),
        config.web_dir.display(),
        db_path,
        telegram_enabled
    );
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind tcp listener");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("serve http");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutting down arena-server cleanly");
}
