//! Aksi khusus panitia (KONTRAK A5): buka, tutup, dan export daftar hadir.
//! CRUD pasangan calon sengaja tidak dibuat (keputusan user): paslon dari seed.

use std::time::Instant;

use axum::{
    Json,
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

use crate::{
    AppState,
    auth::{
        guard::{Info, PANITIA, wajib_role},
        sesi::Sesi,
    },
    error::AppError,
    log::{self, Event},
};

/// Syarat status ada di `WHERE`: dari dua klik bersamaan hanya satu yang berhasil.
/// UPDATE ini juga menunggu suara yang sedang diproses (`FOR SHARE` di `catat_suara`).
const SQL_BUKA: &str = "UPDATE pemilihan SET status = 'dibuka', dibuka_at = now() \
     WHERE id = 1 AND status = 'draft' AND (SELECT count(*) FROM candidates) >= 2";
const SQL_TUTUP: &str = "UPDATE pemilihan SET status = 'ditutup', ditutup_at = now() \
     WHERE id = 1 AND status = 'dibuka'";

pub async fn buka(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Json<Value>, AppError> {
    ubah_status(
        &state,
        &sesi,
        info,
        SQL_BUKA,
        ("buka", "dibuka"),
        "Voting hanya bisa dibuka dari draft dengan minimal 2 kandidat",
    )
    .await
}

pub async fn tutup(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Json<Value>, AppError> {
    ubah_status(
        &state,
        &sesi,
        info,
        SQL_TUTUP,
        ("tutup", "ditutup"),
        "Voting tidak sedang dibuka",
    )
    .await
}

async fn ubah_status(
    state: &AppState,
    sesi: &Sesi,
    info: Info,
    sql: &'static str,
    (aksi, status): (&str, &str),
    pesan_gagal: &'static str,
) -> Result<Json<Value>, AppError> {
    let konteks = wajib_role(sesi, info, &[PANITIA])?;
    if sqlx::query(sql).execute(&state.db).await?.rows_affected() == 0 {
        return Err(AppError::konflik("STATUS_TIDAK_SESUAI", pesan_gagal));
    }
    log::catat_event(Event::AksiPanitia, &konteks, 200, json!({ "aksi": aksi }));
    Ok(Json(json!({ "status": status })))
}

/// Satu sel CSV. Awalan `= + - @` diberi petik supaya tidak dijalankan sebagai
/// rumus saat dibuka di Excel (CSV injection).
fn sel(nilai: &str) -> String {
    let aman = if nilai.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{nilai}")
    } else {
        nilai.to_string()
    };
    if aman.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", aman.replace('"', "\"\""))
    } else {
        aman
    }
}

pub async fn export(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Response, AppError> {
    let konteks = wajib_role(&sesi, info, &[PANITIA])?;
    state
        .batas_export
        .pakai(&sesi.user_id.to_string(), Instant::now())
        .map_err(AppError::terlalu_sering)?;

    // Hanya tiga kolom: tidak ada hash, secret, suara, atau waktu memilih.
    let pemilih: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT username, nama, sudah_memilih FROM users WHERE role = 'pemilih' ORDER BY username",
    )
    .fetch_all(&state.db)
    .await?;

    let mut csv = String::from("username,nama,sudah_memilih\r\n");
    for (username, nama, sudah) in &pemilih {
        csv.push_str(&format!("{},{},{sudah}\r\n", sel(username), sel(nama)));
    }
    log::catat_event(
        Event::AksiPanitia,
        &konteks,
        200,
        json!({ "aksi": "export", "jumlah_baris": pemilih.len() }),
    );
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"daftar-hadir.csv\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        csv,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::sel;

    #[test]
    fn sel_csv_aman() {
        assert_eq!(sel("Sari"), "Sari");
        assert_eq!(sel("Sari, S.Kom"), "\"Sari, S.Kom\"");
        assert_eq!(sel("a\"b"), "\"a\"\"b\"");
        assert_eq!(sel("=1+1"), "'=1+1");
        assert_eq!(sel("@x,y"), "\"'@x,y\"");
    }
}
