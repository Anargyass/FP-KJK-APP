pub mod audit;
pub mod config;
pub mod error;
pub mod health;
pub mod mfa;
pub mod password;

use axum::{Router, routing::get};
use sqlx::PgPool;

/// State yang dibagikan ke semua handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

/// Daftar semua route. Endpoint fitur ditambahkan setelah KONTRAK-API disetujui.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .with_state(state)
}
