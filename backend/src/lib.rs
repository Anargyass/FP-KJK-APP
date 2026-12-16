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
    routing::{get, post},
};
use sqlx::PgPool;

/// Migrasi di `backend/migrations`, ditanam ke binary saat kompilasi.
pub static MIGRASI: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Percobaan MFA per sesi; yang ke-5 gagal menghapus sesi.
pub const MAKS_MFA: usize = 5;

/// State yang dibagikan ke semua handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    /// Tambahkan `Secure` pada cookie (wajib di HTTPS).
    pub cookie_secure: bool,
    /// Kunci AES-256 pembuka secret TOTP.
    pub kunci_totp: [u8; 32],
    /// Cek tanda terima: 10 kali per menit per sesi.
    pub batas_cek: Arc<batas::Batas>,
    /// MFA: 5 kali per sesi (umur sesi menunggu MFA 5 menit).
    pub batas_mfa: Arc<batas::Batas>,
    /// Export: 1 kali per menit per panitia.
    pub batas_export: Arc<batas::Batas>,
    /// Login: 5 kali per menit per pasangan username + IP. Penyerang dari satu IP
    /// tidak bisa mengunci pemilih yang login dari tempat lain.
    pub batas_login: Arc<batas::Batas>,
    /// Login: 20 kali per menit per username dari semua IP, batas atas tebakan sandi.
    pub batas_login_akun: Arc<batas::Batas>,
    /// MFA: 10 percobaan per 15 menit per akun, supaya login ulang tidak menambah jatah tebakan.
    pub batas_mfa_akun: Arc<batas::Batas>,
    /// Kode TOTP yang sudah dipakai.
    pub totp_terpakai: Arc<auth::mfa::Terpakai>,
    /// Reset voting: 5 percobaan per 5 menit per panitia.
    pub batas_reset: Arc<batas::Batas>,
    /// Saklar fitur reset voting (`IZINKAN_RESET`). Bawaan mati.
    pub izinkan_reset: bool,
}

impl AppState {
    pub fn new(db: PgPool, cookie_secure: bool, kunci_totp: [u8; 32]) -> Self {
        Self {
            db,
            cookie_secure,
            kunci_totp,
            batas_cek: Arc::new(batas::Batas::new(10, Duration::from_secs(60))),
            batas_mfa: Arc::new(batas::Batas::new(
                MAKS_MFA,
                Duration::from_secs(auth::sesi::UMUR_MENUNGGU_MFA as u64),
            )),
            batas_export: Arc::new(batas::Batas::new(1, Duration::from_secs(60))),
            batas_login: Arc::new(batas::Batas::new(5, Duration::from_secs(60))),
            batas_login_akun: Arc::new(batas::Batas::new(20, Duration::from_secs(60))),
            batas_mfa_akun: Arc::new(batas::Batas::new(10, Duration::from_secs(900))),
            totp_terpakai: Arc::default(),
            batas_reset: Arc::new(batas::Batas::new(5, Duration::from_secs(300))),
            izinkan_reset: false,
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
        .route("/api/auth/mfa", post(routes::auth::verifikasi_mfa))
        .route("/api/auth/logout", post(routes::auth::logout))
        .route("/api/auth/me", get(routes::auth::me))
        .route("/api/pemilihan", get(routes::pemilihan::lihat))
        .route("/api/kandidat", get(routes::kandidat::daftar))
        .route("/api/suara", post(routes::suara::kirim))
        .route("/api/tanda-terima/cek", post(routes::suara::cek))
        .route("/api/partisipasi", get(routes::laporan::partisipasi))
        .route("/api/hasil", get(routes::laporan::hasil))
        .route("/api/panitia/pemilihan/buka", post(routes::panitia::buka))
        .route("/api/panitia/pemilihan/tutup", post(routes::panitia::tutup))
        .route("/api/panitia/pemilihan/reset", post(routes::panitia::reset))
        .route("/api/riwayat", get(routes::laporan::riwayat))
        .route("/api/panitia/export", get(routes::panitia::export))
        .fallback(tidak_ada)
        .method_not_allowed_fallback(tidak_ada)
        .layer(DefaultBodyLimit::max(routes::badan::BATAS_BODY))
        .layer(middleware::from_fn(routes::badan::wajib_json))
        .with_state(state)
}
