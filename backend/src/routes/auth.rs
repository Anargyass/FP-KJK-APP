//! Login, logout, dan "siapa saya" (KONTRAK A2).

use std::sync::LazyLock;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::badan::Badan;
use crate::{
    AppState,
    auth::{
        guard::{self, Info, PEMILIH},
        password,
        sesi::{self, Sesi},
    },
    error::AppError,
    log::{self, Event},
};

/// Dipakai saat username tidak ada, supaya lama responsnya sama dengan sandi salah.
static HASH_PALSU: LazyLock<String> =
    LazyLock::new(|| password::hash("sandi-palsu").expect("argon2 gagal"));

/// Hitung hash palsu saat server menyala, bukan saat login pertama.
pub fn siapkan_hash_palsu() {
    LazyLock::force(&HASH_PALSU);
}

#[derive(Deserialize)]
pub struct Masuk {
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
}

#[derive(sqlx::FromRow)]
struct Pengguna {
    id: i64,
    nama: String,
    password_hash: String,
    role: String,
    sudah_memilih: bool,
}

fn periksa(nilai: &str, maks: usize) -> Option<&'static str> {
    if nilai.is_empty() {
        Some("Wajib diisi")
    } else if nilai.chars().count() > maks {
        Some("Terlalu panjang")
    } else if nilai.contains('\0') {
        Some("Karakter tidak diizinkan")
    } else {
        None
    }
}

pub async fn login(
    State(state): State<AppState>,
    Info(mut k): Info,
    headers: HeaderMap,
    Badan(masuk): Badan<Masuk>,
) -> Result<Response, AppError> {
    let salah: Vec<_> = [
        ("username", periksa(&masuk.username, 32)),
        ("password", periksa(&masuk.password, 128)),
    ]
    .into_iter()
    .filter_map(|(field, pesan)| Some((field, pesan?)))
    .collect();
    if !salah.is_empty() {
        return Err(AppError::validasi(salah));
    }

    let pengguna: Option<Pengguna> = sqlx::query_as(
        "SELECT id, nama, password_hash, role, sudah_memilih FROM users WHERE username = $1",
    )
    .bind(&masuk.username)
    .fetch_optional(&state.db)
    .await?;

    // Argon2 berat: dijalankan di thread terpisah, termasuk saat akun tidak ada.
    let hash = pengguna
        .as_ref()
        .map_or_else(|| HASH_PALSU.clone(), |p| p.password_hash.clone());
    let sandi = masuk.password;
    let cocok = tokio::task::spawn_blocking(move || password::verify(&sandi, &hash))
        .await
        .map_err(AppError::server)?;

    let p = match pengguna {
        Some(p) if cocok => p,
        lain => {
            let alasan = if lain.is_some() {
                "password_salah"
            } else {
                "tidak_ada"
            };
            log::catat_event(
                Event::LoginGagal,
                &k,
                401,
                json!({ "username": masuk.username, "alasan": alasan }),
            );
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "LOGIN_GAGAL",
                "NIM/username atau password salah",
            ));
        }
    };

    // Sesi lama dari browser ini dicabut (cegah session fixation).
    if let Some(lama) = guard::token(&headers) {
        sesi::hapus(&state.db, lama).await?;
    }

    let perlu_mfa = p.role != PEMILIH;
    let umur = if perlu_mfa {
        sesi::UMUR_MENUNGGU_MFA
    } else {
        sesi::UMUR_PEMILIH
    };
    let token = sesi::buat(&state.db, p.id, !perlu_mfa, umur).await?;

    // Untuk admin, `login_sukses` baru dicatat setelah MFA.
    if !perlu_mfa {
        k.user_id = Some(p.id);
        k.role = Some(p.role.clone());
        log::catat_event(
            Event::LoginSukses,
            &k,
            200,
            json!({ "username": masuk.username }),
        );
    }

    let body = json!({
        "user": { "id": p.id, "nama": p.nama, "role": p.role, "sudah_memilih": p.sudah_memilih },
        "perlu_mfa": perlu_mfa,
    });
    let cookie = sesi::cookie(&token, umur, state.cookie_secure);
    Ok(([(header::SET_COOKIE, cookie)], Json(body)).into_response())
}

pub async fn logout(
    State(state): State<AppState>,
    _sesi: Sesi,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(token) = guard::token(&headers) {
        sesi::hapus(&state.db, token).await?;
    }
    let cookie = sesi::cookie("", 0, state.cookie_secure);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

pub async fn me(s: Sesi) -> Json<Value> {
    Json(json!({
        "id": s.user_id,
        "username": s.username,
        "nama": s.nama,
        "role": s.role,
        "mfa_ok": s.mfa_ok,
        "sudah_memilih": s.sudah_memilih,
    }))
}
