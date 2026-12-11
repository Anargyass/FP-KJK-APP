pub mod auth;
pub mod config;
pub mod error;
pub mod log;
pub mod routes;
pub mod seed;

use axum::{Router, routing::get};
use sqlx::PgPool;

/// Migrasi di `backend/migrations`, ditanam ke binary saat kompilasi.
pub static MIGRASI: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// State yang dibagikan ke semua handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

/// Daftar semua route.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(routes::health::health))
        .fallback(|| async { error::AppError::tidak_ditemukan() })
        .with_state(state)
}
