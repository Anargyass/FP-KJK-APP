//! Persiapan tes integrasi. Butuh postgres dengan role dari `deploy/db/00-roles.sh`
//! (lihat `backend/uji.sh`).
#![allow(dead_code)]

use axum::{Router, body::Body, http::Request};
use http_body_util::BodyExt;
use pemira_backend::{AppState, MIGRASI, seed};
use sqlx::PgPool;
use tower::ServiceExt;

pub const KUNCI: [u8; 32] = [9; 32];

pub struct Siap {
    /// Role `pemira_app`: sama dengan yang dipakai server.
    pub app: PgPool,
    /// Role `pemira_migrate`: pemilik tabel.
    pub owner: PgPool,
    pub akun: Vec<seed::Akun>,
}

impl Siap {
    pub fn sandi(&self, username: &str) -> &str {
        &self
            .akun
            .iter()
            .find(|a| a.username == username)
            .unwrap()
            .password
    }
}

async fn konek(var: &str) -> PgPool {
    let url = std::env::var(var).unwrap_or_else(|_| panic!("{var} belum diisi"));
    PgPool::connect(&url).await.unwrap()
}

/// Migrasi, kosongkan data, lalu seed ulang. Jalankan dengan `--test-threads=1`.
pub async fn siapkan(status: &str) -> Siap {
    let owner = konek("TEST_MIGRATE_URL").await;
    MIGRASI.run(&owner).await.unwrap();
    sqlx::query(
        "TRUNCATE users, sessions, candidates, ballots, tanda_terima, pemilihan, riwayat_putaran \
         RESTART IDENTITY",
    )
    .execute(&owner)
    .await
    .unwrap();
    let akun = seed::jalankan(&owner, &KUNCI, "Pemira", status)
        .await
        .unwrap();
    Siap {
        app: konek("TEST_APP_URL").await,
        owner,
        akun,
    }
}

pub struct Jawaban {
    pub teks: String,
    pub retry_after: Option<String>,
    pub status: u16,
    pub cookie: Option<String>,
    pub body: serde_json::Value,
}

impl Jawaban {
    /// `pemira_sesi=...` saja, untuk dikirim balik.
    pub fn sesi(&self) -> String {
        self.cookie
            .as_deref()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }
}

pub fn aplikasi(s: &Siap, cookie_secure: bool) -> Router {
    pemira_backend::app(AppState::new(s.app.clone(), cookie_secure, KUNCI))
}

/// Sama dengan `aplikasi`, dengan fitur reset voting dinyalakan (`IZINKAN_RESET=true`).
pub fn aplikasi_reset(s: &Siap) -> Router {
    let mut state = AppState::new(s.app.clone(), false, KUNCI);
    state.izinkan_reset = true;
    pemira_backend::app(state)
}

/// Kirim satu request. `body` selain `None` otomatis berlabel JSON.
pub async fn kirim(
    app: &Router,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<serde_json::Value>,
) -> Jawaban {
    let mut req = Request::builder().method(method).uri(path);
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    if method != "GET" {
        req = req.header("content-type", "application/json");
    }
    let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
    jalankan(app, req.body(body).unwrap()).await
}

pub async fn jalankan(app: &Router, req: Request<Body>) -> Jawaban {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let cookie = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_string());
    let retry_after = res
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    Jawaban {
        teks: String::from_utf8_lossy(&bytes).into_owned(),
        retry_after,
        status,
        cookie,
        body,
    }
}

pub async fn masuk(app: &Router, s: &Siap, username: &str) -> Jawaban {
    let body = serde_json::json!({"username": username, "password": s.sandi(username)});
    kirim(app, "POST", "/api/auth/login", None, Some(body)).await
}
