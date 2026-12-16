//! Aksi khusus panitia (KONTRAK A5): buka, tutup, reset, dan export daftar hadir.
//! CRUD pasangan calon sengaja tidak dibuat (keputusan user): paslon dari seed.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use axum::{
    Json,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::badan::Badan;
use crate::{
    AppState,
    auth::{
        guard::{Info, PANITIA, wajib_role},
        mfa, rahasia,
        sesi::Sesi,
    },
    error::AppError,
    log::{self, Event},
};

/// Kata yang wajib diketik panitia di dialog reset.
pub const KATA_RESET: &str = "RESET";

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

#[derive(Deserialize)]
pub struct IsiReset {
    #[serde(default)]
    kode: String,
    #[serde(default)]
    konfirmasi: String,
}

/// Reset voting yang sudah ditutup ke draft, untuk simulasi berulang.
/// Pagar: role panitia, saklar `IZINKAN_RESET`, ketik "RESET", kode MFA baru, batas
/// percobaan, status harus `ditutup`. Penghapusan dikerjakan fungsi database
/// `reset_pemilihan` (migrasi 0006) yang selalu mengarsipkan hasil dulu.
pub async fn reset(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
    Badan(isi): Badan<IsiReset>,
) -> Result<Json<Value>, AppError> {
    let konteks = wajib_role(&sesi, info, &[PANITIA])?;

    if !state.izinkan_reset {
        log::catat_event(
            Event::AksesDitolak,
            &konteks,
            403,
            json!({ "aksi": "reset", "alasan": "fitur_mati" }),
        );
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "FITUR_MATI",
            "Reset voting tidak diaktifkan di server ini",
        ));
    }

    let mut salah = Vec::new();
    if isi.kode.len() != 6 || !isi.kode.bytes().all(|b| b.is_ascii_digit()) {
        salah.push(("kode", "Harus 6 digit angka"));
    }
    if isi.konfirmasi != KATA_RESET {
        salah.push(("konfirmasi", "Ketik RESET dengan huruf besar"));
    }
    if !salah.is_empty() {
        return Err(AppError::validasi(salah));
    }

    // Cek status dulu supaya kode MFA tidak terbuang saat reset memang belum boleh.
    let status: String = sqlx::query_scalar("SELECT status FROM pemilihan WHERE id = 1")
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(AppError::tidak_ditemukan)?;
    if status != "ditutup" {
        return Err(AppError::konflik(
            "STATUS_TIDAK_SESUAI",
            "Reset hanya bisa setelah voting ditutup",
        ));
    }

    // Jatah diambil sebelum kode dicek, supaya request serentak ikut terhitung.
    let kunci = sesi.user_id.to_string();
    let ke = state
        .batas_reset
        .pakai(&kunci, Instant::now())
        .map_err(AppError::terlalu_sering)?;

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
            &konteks,
            403,
            json!({ "username": sesi.username, "aksi": "reset", "percobaan_ke": ke }),
        );
        // Bukan 401: sesi tetap sah, hanya kode untuk aksi ini yang salah.
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "MFA_GAGAL",
            "Kode MFA salah atau sudah dipakai. Tunggu kode berikutnya",
        ));
    }

    let arsip: Option<i64> = sqlx::query_scalar("SELECT reset_pemilihan($1)")
        .bind(sesi.user_id)
        .fetch_one(&state.db)
        .await?;
    let Some(arsip) = arsip else {
        return Err(AppError::konflik(
            "STATUS_TIDAK_SESUAI",
            "Reset hanya bisa setelah voting ditutup",
        ));
    };
    log::catat_event(
        Event::AksiPanitia,
        &konteks,
        200,
        json!({ "aksi": "reset", "putaran_arsip": arsip }),
    );
    Ok(Json(json!({ "status": "draft", "putaran_arsip": arsip })))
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
