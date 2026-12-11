pub mod auth;
pub mod batas;
pub mod config;
pub mod error;
pub mod log;
pub mod routes;
pub mod seed;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{any, get, post},
};
use sqlx::PgPool;

/// Migrasi di `backend/migrations`, ditanam ke binary saat kompilasi.
pub static MIGRASI: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// State yang dibagikan ke semua handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    /// Tambahkan `Secure` pada cookie (wajib di HTTPS).
    pub cookie_secure: bool,
    /// Cek tanda terima: 10 kali per menit per sesi.
    pub batas_cek: Arc<batas::Batas>,
}

impl AppState {
    pub fn new(db: PgPool, cookie_secure: bool) -> Self {
        Self {
            db,
            cookie_secure,
            batas_cek: Arc::new(batas::Batas::new(10, Duration::from_secs(60))),
        }
    }
}

/// Daftar semua route.
pub fn app(state: AppState) -> Router {
    routes::auth::siapkan_hash_palsu();
    let tidak_ada = || async { error::AppError::tidak_ditemukan() };

    Router::new()
        .route("/health", get(routes::health::health))
        .route("/api/auth/login", post(routes::auth::login))
        .route("/api/auth/logout", post(routes::auth::logout))
        .route("/api/auth/me", get(routes::auth::me))
        .route("/api/pemilihan", get(routes::pemilihan::lihat))
        .route("/api/kandidat", get(routes::kandidat::daftar))
        .route("/api/suara", post(routes::suara::kirim))
        .route("/api/tanda-terima/cek", post(routes::suara::cek))
        .route("/api/panitia/{*sisa}", any(routes::panitia::belum_ada))
        .fallback(tidak_ada)
        .method_not_allowed_fallback(tidak_ada)
        .layer(DefaultBodyLimit::max(routes::badan::BATAS_BODY))
        .layer(middleware::from_fn(routes::badan::wajib_json))
        .with_state(state)
}
