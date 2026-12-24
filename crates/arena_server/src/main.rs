use arena_core::chains::tower::ChainTowerSeed;
use arena_server::{
    AppState,
    db::Db,
    routes::{RateLimiter, ServerConfig, build_router},
    telegram::{DEFAULT_BOT_USERNAME, load_bot_token, run_polling_loop},
};
use std::{net::SocketAddr, path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

fn load_seed_from_env() -> Option<ChainTowerSeed> {
    let path = std::env::var("ARENA_TOWER_SEED").ok()?;
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let raw = std::fs::read_to_string(trimmed)
        .unwrap_or_else(|e| panic!("failed to read ARENA_TOWER_SEED ({trimmed}): {e}"));
    Some(
        ChainTowerSeed::from_json(&raw)
            .unwrap_or_else(|e| panic!("invalid ARENA_TOWER_SEED ({trimmed}): {e}")),
    )
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "arena_server=info,tower_http=info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let db_path = std::env::var("ARENA_DB").unwrap_or_else(|_| "data/arena.db".into());
    let custom_seed = load_seed_from_env();

    // Explicit one-time clean-start maintenance CLI (`makscee/games#153`, `#161`).
    // Never runs during ordinary deploys or server startups.
    if args.iter().any(|a| a == "--clean-reset-db") {
        if !args.iter().any(|a| a == "--yes-wipe-all-arena-data") {
            eprintln!(
                "Refusing clean reset without explicit --yes-wipe-all-arena-data confirmation."
            );
            std::process::exit(2);
        }
        let path = PathBuf::from(&db_path);
        match Db::clean_reset_file(&path, custom_seed.as_ref()) {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("serialize clean reset report")
                );
                return;
            }
            Err(e) => {
                eprintln!("Clean reset failed: {e}");
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--init-only") {
        let path = PathBuf::from(&db_path);
        let db = if db_path == ":memory:" {
            Db::open_in_memory_with_seed(custom_seed.as_ref())
        } else {
            Db::open_with_seed(&path, custom_seed.as_ref())
        };
        match db {
            Ok(db) => {
                let report = db
                    .clean_reset_report(&path)
                    .expect("read db status report");
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("serialize db report")
                );
                return;
            }
            Err(e) => {
                eprintln!("Database init failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8791);
    let base_path = std::env::var("BASE_PATH").unwrap_or_default();
    let public_base = std::env::var("ARENA_PUBLIC_BASE").unwrap_or_default();
    let public_origin = std::env::var("ARENA_PUBLIC_ORIGIN")
        .unwrap_or_else(|_| "https://arena.makscee.ru".into());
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
        Db::open_in_memory_with_seed(custom_seed.as_ref()).expect("open in-memory db")
    } else {
        Db::open_with_seed(&PathBuf::from(&db_path), custom_seed.as_ref())
            .expect("open sqlite db")
    };
    let db = Arc::new(Mutex::new(db));

    if let Some(token) = bot_token {
        let db_clone = db.clone();
        tokio::spawn(async move {
            run_polling_loop(db_clone, token).await;
        });
    } else {
        tracing::info!(
            "ARENA_TELEGRAM_BOT_TOKEN / ARENA_TELEGRAM_ENV not set; Telegram bot poller disabled"
        );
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
