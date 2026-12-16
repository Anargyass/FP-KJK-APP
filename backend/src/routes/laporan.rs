//! Partisipasi dan hasil, untuk panitia dan pengawas (KONTRAK A5).

use axum::{Json, extract::State};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    AppState,
    auth::{
        guard::{Info, PANITIA, PENGAWAS, wajib_role},
        sesi::Sesi,
    },
    error::AppError,
};

pub async fn partisipasi(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Json<Value>, AppError> {
    wajib_role(&sesi, info, &[PANITIA, PENGAWAS])?;
    // Dihitung di database dalam satu query.
    let (status, total, sudah): (String, i64, i64) = sqlx::query_as(
        "SELECT p.status, count(u.id), count(u.id) FILTER (WHERE u.sudah_memilih) \
         FROM pemilihan p LEFT JOIN users u ON u.role = 'pemilih' \
         WHERE p.id = 1 GROUP BY p.status",
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(AppError::tidak_ditemukan)?;
    // Satu angka di belakang koma.
    let persen = if total == 0 {
        0.0
    } else {
        (sudah as f64 * 1000.0 / total as f64).round() / 10.0
    };
    Ok(Json(json!({
        "status": status,
        "total_pemilih": total,
        "sudah_memilih": sudah,
        "persen": persen,
        // Supaya panel tahu tombol reset perlu ditampilkan atau tidak.
        "reset_aktif": state.izinkan_reset,
    })))
}

/// Arsip putaran yang sudah direset (migrasi 0006), terbaru dulu. Panitia dan
/// pengawas sama-sama melihat, jadi reset tidak bisa disembunyikan dari pengawas.
pub async fn riwayat(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Json<Value>, AppError> {
    wajib_role(&sesi, info, &[PANITIA, PENGAWAS])?;
    type Baris = (
        i64,
        DateTime<Utc>,
        String,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        i32,
        i32,
        i32,
        String,
    );
    // `hasil::text` lalu diurai di sini: fitur JSON sqlx tidak dipasang.
    let baris: Vec<Baris> = sqlx::query_as(
        "SELECT id, direset_at, direset_oleh, dibuka_at, ditutup_at, \
                total_pemilih, sudah_memilih, total_suara, hasil::text \
         FROM riwayat_putaran ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&state.db)
    .await?;
    let iso = |t: Option<DateTime<Utc>>| t.map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true));
    let putaran: Vec<Value> = baris
        .into_iter()
        .map(|(id, direset, oleh, dibuka, ditutup, total, sudah, suara, hasil)| {
            json!({
                "id": id,
                "direset_at": iso(Some(direset)),
                "direset_oleh": oleh,
                "dibuka_at": iso(dibuka),
                "ditutup_at": iso(ditutup),
                "total_pemilih": total,
                "sudah_memilih": sudah,
                "total_suara": suara,
                "hasil": serde_json::from_str::<Value>(&hasil).unwrap_or(Value::Array(vec![])),
            })
        })
        .collect();
    Ok(Json(json!({ "putaran": putaran })))
}

#[derive(Serialize, sqlx::FromRow)]
struct Perolehan {
    kandidat_id: i32,
    nomor_urut: i32,
    nama_ketua: String,
    nama_wakil: String,
    jumlah: i64,
}

pub async fn hasil(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Json<Value>, AppError> {
    wajib_role(&sesi, info, &[PANITIA, PENGAWAS])?;
    let ditutup: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT ditutup_at FROM pemilihan WHERE id = 1 AND status = 'ditutup'")
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| AppError::konflik("STATUS_TIDAK_SESUAI", "Hasil belum tersedia"))?;
    // `v_hasil` sendiri juga kosong selama belum ditutup (lapis kedua).
    let hasil: Vec<Perolehan> = sqlx::query_as(
        "SELECT kandidat_id, nomor_urut, nama_ketua, nama_wakil, jumlah \
         FROM v_hasil ORDER BY nomor_urut",
    )
    .fetch_all(&state.db)
    .await?;
    let total: i64 = hasil.iter().map(|h| h.jumlah).sum();
    Ok(Json(json!({
        "ditutup_at": ditutup.map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true)),
        "total_suara": total,
        "hasil": hasil,
    })))
}
