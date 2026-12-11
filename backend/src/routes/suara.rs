//! Memilih dan cek tanda terima (KONTRAK A4, RANCANGAN §4).

use std::time::Instant;

use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::badan::Badan;
use crate::{
    AppState,
    auth::{
        acak::teks_acak,
        guard::{Info, PEMILIH, wajib_role},
        sesi::Sesi,
    },
    error::AppError,
    log::{self, Event},
};

#[derive(Deserialize)]
pub struct Pilihan {
    kandidat_id: Option<i32>,
}

#[derive(Deserialize)]
pub struct Cek {
    #[serde(default)]
    kode: String,
}

fn konflik(kode: &'static str, pesan: &'static str) -> AppError {
    AppError::new(StatusCode::CONFLICT, kode, pesan)
}

/// Satu transaksi: semua berhasil, atau tidak ada yang berubah.
/// Keluar lebih awal membuat `tx` dibuang, dan itu berarti ROLLBACK.
pub async fn catat_suara(
    db: &PgPool,
    user_id: i64,
    kandidat_id: i32,
    kode: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin().await?;

    // FOR SHARE: penutupan voting menunggu suara yang sedang diproses.
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM pemilihan WHERE id = 1 FOR SHARE")
            .fetch_optional(&mut *tx)
            .await?;
    if status.as_deref() != Some("dibuka") {
        return Err(konflik("STATUS_TIDAK_SESUAI", "Voting tidak sedang dibuka"));
    }

    let ada: Option<i32> = sqlx::query_scalar("SELECT id FROM candidates WHERE id = $1")
        .bind(kandidat_id)
        .fetch_optional(&mut *tx)
        .await?;
    if ada.is_none() {
        return Err(AppError::validasi([("kandidat_id", "Kandidat tidak ada")]));
    }

    // Update bersyarat: dari dua request bersamaan hanya satu yang mengubah baris.
    let ubah = sqlx::query(
        "UPDATE users SET sudah_memilih = true \
         WHERE id = $1 AND role = 'pemilih' AND sudah_memilih = false",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    if ubah.rows_affected() == 0 {
        return Err(konflik("SUDAH_MEMILIH", "Kamu sudah memilih"));
    }

    // Tanpa RETURNING (aplikasi tidak punya SELECT) dan tanpa id pemilih.
    sqlx::query("INSERT INTO ballots (kandidat_id) VALUES ($1)")
        .bind(kandidat_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO tanda_terima (kode) VALUES ($1)")
        .bind(kode)
        .execute(&mut *tx)
        .await
        .map_err(|error| match &error {
            sqlx::Error::Database(e) if e.is_unique_violation() => {
                konflik("COBA_LAGI", "Terjadi bentrok, silakan coba lagi")
            }
            _ => AppError::from(error),
        })?;

    tx.commit().await?;
    Ok(())
}

/// Format `XXXX-XXXX-XXXX`.
fn kode_baru() -> String {
    format!("{}-{}-{}", teks_acak(4), teks_acak(4), teks_acak(4))
}

pub async fn kirim(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
    Badan(pilihan): Badan<Pilihan>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let konteks = wajib_role(&sesi, info, &[PEMILIH])?;
    let kandidat_id = pilihan
        .kandidat_id
        .ok_or_else(|| AppError::validasi([("kandidat_id", "Wajib diisi")]))?;
    let kode = kode_baru();
    catat_suara(&state.db, sesi.user_id, kandidat_id, &kode).await?;

    // Sengaja tanpa kandidat dan tanpa kode.
    log::catat_event(Event::SuaraMasuk, &konteks, 201, json!({}));
    Ok((
        StatusCode::CREATED,
        Json(json!({ "kode_tanda_terima": kode })),
    ))
}

pub async fn cek(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
    Badan(cek): Badan<Cek>,
) -> Result<Json<Value>, AppError> {
    wajib_role(&sesi, info, &[PEMILIH])?;
    if let Err(detik) = state.batas_cek.pakai(&sesi.id_hash, Instant::now()) {
        let mut error = AppError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "TERLALU_SERING",
            "Terlalu sering mencoba, tunggu sebentar",
        );
        error.retry_after = Some(detik);
        return Err(error);
    }

    let kode = cek.kode.trim().to_ascii_uppercase();
    if kode.is_empty() || kode.len() > 32 || kode.contains('\0') {
        return Err(AppError::validasi([("kode", "Kode tidak valid")]));
    }
    let tercatat: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM tanda_terima WHERE kode = $1)")
            .bind(kode)
            .fetch_one(&state.db)
            .await?;
    Ok(Json(json!({ "tercatat": tercatat })))
}
