//! Standalone Rust HTTP+SQLite Async PvP server & coronation CLI for Arena of Ideas
//! 3×3 Flip-Reveal Chain Grid (`makscee/games#50`, Slice 2 `makscee/games#52`).
//!
//! Usage:
//!   arena_server serve [--bind 127.0.0.1:8788] [--db arena_pvp.sqlite] [--catalog path.json] [--pool-version grid-v1] [--day YYYY-MM-DD]
//!   arena_server coronate --db arena_pvp.sqlite [--from-day YYYY-MM-DD] [--to-day YYYY-MM-DD] [--pool-version grid-v1] [--catalog path.json]
//!   arena_server status --db arena_pvp.sqlite [--day YYYY-MM-DD] [--pool-version grid-v1] [--catalog path.json]
//!
//! Note: Live (`arena.makscee.ru` / `mvp-live`) stays dark; default bind port is `8788` (outside
//! reserved m1 ports `8791–8797`).

use std::path::PathBuf;
use std::sync::Arc;

use arena_of_ideas::async_pvp::{
    AsyncPvpService, CoronationRequest, DEFAULT_BIND_ADDR, DEFAULT_POOL_VERSION,
    current_utc_day_key, default_grid_catalog, serve_blocking,
};
use arena_of_ideas::grid_cards::{GridCardDef, GridCatalog};

fn main() {
    if let Err(err) = run_cli() {
        eprintln!("arena_server error: {err}");
        std::process::exit(1);
    }
}

fn run_cli() -> Result<(), String> {
    let mut args = std::env::args().skip(1).peekable();
    let sub = match args.peek().map(String::as_str) {
        Some("serve") => {
            args.next();
            "serve"
        }
        Some("coronate") => {
            args.next();
            "coronate"
        }
        Some("status") => {
            args.next();
            "status"
        }
        Some("-h" | "--help" | "help") => {
            print_usage();
            return Ok(());
        }
        _ => "serve",
    };

    let mut bind = DEFAULT_BIND_ADDR.to_string();
    let mut db_path = PathBuf::from("arena_pvp.sqlite");
    let mut catalog_path: Option<PathBuf> = None;
    let mut pool_version = DEFAULT_POOL_VERSION.to_string();
    let mut day_override: Option<String> = None;
    let mut from_day: Option<String> = None;
    let mut to_day: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                bind = args
                    .next()
                    .ok_or("--bind requires ADDR (e.g. 127.0.0.1:8788)")?;
            }
            "--db" => {
                db_path = PathBuf::from(args.next().ok_or("--db requires PATH or :memory:")?);
            }
            "--catalog" => {
                catalog_path = Some(PathBuf::from(
                    args.next().ok_or("--catalog requires JSON file path")?,
                ));
            }
            "--pool-version" => {
                pool_version = args
                    .next()
                    .ok_or("--pool-version requires VERSION (e.g. grid-v1)")?;
            }
            "--day" => {
                day_override = Some(args.next().ok_or("--day requires YYYY-MM-DD")?);
            }
            "--from-day" => {
                from_day = Some(args.next().ok_or("--from-day requires YYYY-MM-DD")?);
            }
            "--to-day" => {
                to_day = Some(args.next().ok_or("--to-day requires YYYY-MM-DD")?);
            }
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            other => return Err(format!("unknown argument '{other}' (try --help)")),
        }
    }

    let catalog = load_catalog(catalog_path.as_deref())?;
    let mut service = AsyncPvpService::open_with_pool_version(&db_path, &pool_version, catalog)
        .map_err(|e| format!("open service: {e}"))?;
    if let Some(ref day) = day_override {
        service = service
            .with_fixed_day(day)
            .map_err(|e| format!("invalid --day: {e}"))?;
    }

    match sub {
        "serve" => {
            let service = Arc::new(service);
            let health = service.health().map_err(|e| e.to_string())?;
            eprintln!(
                "arena_server listening on http://{bind} (db={}, pool={}, day={}, champion={}, cards={})",
                db_path.display(),
                health.pool_version,
                health.day_key,
                health.champion_id,
                health.catalog_cards
            );
            serve_blocking(&bind, service).map_err(|e| e.to_string())
        }
        "coronate" => {
            let from = from_day
                .or(day_override)
                .unwrap_or_else(current_utc_day_key);
            let res = service
                .coronate(CoronationRequest {
                    from_day_key: from,
                    to_day_key: to_day,
                    pool_version: Some(pool_version),
                })
                .map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&res).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        "status" => {
            let day = day_override.unwrap_or_else(|| service.current_day_key());
            let champ = service
                .get_champion(Some(&day), Some(&pool_version), None)
                .map_err(|e| e.to_string())?;
            let contenders = service
                .get_contenders(Some(&day), Some(&pool_version))
                .map_err(|e| e.to_string())?;
            let ghosts = service
                .ghost_counts_by_round(Some(&pool_version))
                .map_err(|e| e.to_string())?;
            let payload = serde_json::json!({
                "day_key": day,
                "pool_version": pool_version,
                "champion": champ.champion,
                "champion_beaten_today": contenders.champion_beaten_today,
                "total_contenders": contenders.total_contenders,
                "top3": contenders.top3,
                "ghost_counts_by_round": ghosts,
            });
            let json = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn load_catalog(path: Option<&std::path::Path>) -> Result<GridCatalog, String> {
    let cat = match path {
        Some(p) => {
            let raw = std::fs::read_to_string(p)
                .map_err(|e| format!("read catalog '{}': {e}", p.display()))?;
            let cards: Vec<GridCardDef> = serde_json::from_str(&raw)
                .map_err(|e| format!("parse catalog '{}': {e}", p.display()))?;
            GridCatalog::from_cards(cards)
        }
        None => default_grid_catalog(),
    };
    if cat.shop_cards().is_empty() {
        return Err("catalog must contain at least one non-token card".into());
    }
    Ok(cat)
}

fn print_usage() {
    println!(
        "arena_server — Arena of Ideas 3×3 Chain Grid Async PvP server & coronation CLI\n\
         \n\
         Subcommands:\n\
           serve      Start the HTTP+SQLite Async PvP server (default)\n\
                      --bind ADDR             Bind address (default {DEFAULT_BIND_ADDR})\n\
                      --db PATH               SQLite file path or :memory: (default arena_pvp.sqlite)\n\
                      --catalog FILE          Optional GridCardDef[] JSON override\n\
                      --pool-version VER      Active pool version (default {DEFAULT_POOL_VERSION})\n\
                      --day YYYY-MM-DD        Optional fixed UTC day key override\n\
           coronate   Run deterministic nightly coronation rollover\n\
                      --db PATH               SQLite file path\n\
                      --from-day DAY          Day whose #1 contender is crowned (default today UTC)\n\
                      --to-day DAY            Target day to crown (default from-day + 1)\n\
                      --pool-version VER      Pool version to coronate (default {DEFAULT_POOL_VERSION})\n\
                      --catalog FILE          Optional GridCardDef[] JSON override\n\
           status     Print locked Daily Champion, Top-3 Contenders & ghost counts as JSON\n\
                      --db PATH               SQLite file path\n\
                      --day YYYY-MM-DD        Optional UTC day key\n\
                      --pool-version VER      Pool version (default {DEFAULT_POOL_VERSION})\n\
                      --catalog FILE          Optional GridCardDef[] JSON override"
    );
}
