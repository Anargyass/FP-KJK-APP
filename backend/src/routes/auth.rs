//! Login, MFA, logout, dan "siapa saya" (KONTRAK A2).

use std::{
    sync::LazyLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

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
        guard::{self, Info, PANITIA, PEMILIH, PENGAWAS},
        mfa, password, rahasia,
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

    // Batas sebelum query dan Argon2 supaya tebakan beruntun tidak membebani server.
    // Per username + IP (IP diisi Nginx, nilai klien ditimpa), lalu batas total per username.
    let kunci = masuk.username.trim().to_lowercase();
    let kini = Instant::now();
    state
        .batas_login
        .pakai(&format!("{kunci}|{}", k.ip), kini)
        .map_err(AppError::terlalu_sering)?;
    state
        .batas_login_akun
        .pakai(&kunci, kini)
        .map_err(AppError::terlalu_sering)?;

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

#[derive(Deserialize)]
pub struct KodeMfa {
    #[serde(default)]
    kode: String,
}

fn sesi_habis() -> AppError {
    AppError::new(
        StatusCode::UNAUTHORIZED,
        "BELUM_LOGIN",
        "Silakan masuk dulu",
    )
}

/// Langkah kedua login admin: cek kode TOTP, lalu ganti sesi (KONTRAK A2).
pub async fn verifikasi_mfa(
    State(state): State<AppState>,
    sesi: Sesi,
    Info(mut k): Info,
    headers: HeaderMap,
    Badan(isi): Badan<KodeMfa>,
) -> Result<Response, AppError> {
    k.user_id = Some(sesi.user_id);
    k.role = Some(sesi.role.clone());

    // Hanya sesi admin yang sedang menunggu MFA. Pemilih selalu `mfa_ok`.
    if sesi.mfa_ok {
        log::catat_event(
            Event::AksesDitolak,
            &k,
            403,
            json!({ "butuh_role": [PANITIA, PENGAWAS] }),
        );
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "AKSES_DITOLAK",
            "Kamu tidak punya akses ke fitur ini",
        ));
    }
    if isi.kode.len() != 6 || !isi.kode.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::validasi([("kode", "Harus 6 digit angka")]));
    }

    let lama = guard::token(&headers).ok_or_else(sesi_habis)?;
    // Jatah diambil sebelum kode dicek, supaya request serentak ikut terhitung.
    // Batas per akun dulu: login ulang membuat sesi baru, tapi jatah ini tidak ikut baru.
    state
        .batas_mfa_akun
        .pakai(&sesi.user_id.to_string(), Instant::now())
        .map_err(AppError::terlalu_sering)?;
    let Ok(ke) = state.batas_mfa.pakai(&sesi.id_hash, Instant::now()) else {
        sesi::hapus(&state.db, lama).await?;
        return Err(sesi_habis());
    };

    let (isi_secret, nonce): (Vec<u8>, Vec<u8>) =
        sqlx::query_as("SELECT totp_secret_enc, totp_nonce FROM users WHERE id = $1")
            .bind(sesi.user_id)
            .fetch_one(&state.db)
            .await?;
    let secret = rahasia::dekripsi(&state.kunci_totp, sesi.user_id, &isi_secret, &nonce)
        .map_err(AppError::server)?;
    let kini = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(AppError::server)?
        .as_secs();
    let cocok = mfa::verify_code(&secret, &isi.kode, kini)
        .is_some_and(|langkah| state.totp_terpakai.pakai(sesi.user_id, langkah));

    if !cocok {
        log::catat_event(
            Event::MfaGagal,
            &k,
            401,
            json!({ "username": sesi.username, "percobaan_ke": ke }),
        );
        if ke >= crate::MAKS_MFA {
            sesi::hapus(&state.db, lama).await?;
            return Err(sesi_habis());
        }
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "MFA_GAGAL",
            "Kode MFA salah",
        ));
    }

    // Token baru setelah naik hak (cegah session fixation).
    sesi::hapus(&state.db, lama).await?;
    let token = sesi::buat(&state.db, sesi.user_id, true, sesi::UMUR_ADMIN).await?;
    log::catat_event(
        Event::LoginSukses,
        &k,
        200,
        json!({ "username": sesi.username }),
    );
    let body = json!({
        "user": { "id": sesi.user_id, "nama": sesi.nama, "role": sesi.role, "sudah_memilih": sesi.sudah_memilih },
    });
    let cookie = sesi::cookie(&token, sesi::UMUR_ADMIN, state.cookie_secure);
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
