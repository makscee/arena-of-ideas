pub mod chains_db;
pub mod db;
pub mod routes;
pub mod telegram;

use db::Db;
use routes::{RateLimiter, ServerConfig};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Db>>,
    pub config: Arc<ServerConfig>,
    pub limiter: Arc<RateLimiter>,
}
