//! GET /api/kandidat?cari= (KONTRAK A3). Endpoint demo SQL injection.

use axum::{
    Json,
    extract::{Query, State, rejection::QueryRejection},
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    auth::{
        guard::{Info, SEMUA, wajib_role},
        sesi::Sesi,
    },
    error::AppError,
};

#[derive(Deserialize)]
pub struct Cari {
    #[serde(default)]
    cari: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Kandidat {
    id: i32,
    nomor_urut: i32,
    nama_ketua: String,
    prodi_ketua: String,
    nama_wakil: String,
    prodi_wakil: String,
    visi: String,
}

pub async fn daftar(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
    query: Result<Query<Cari>, QueryRejection>,
) -> Result<Json<Vec<Kandidat>>, AppError> {
    wajib_role(&sesi, info, SEMUA)?;
    let buruk = |pesan| AppError::validasi([("cari", pesan)]);
    let Query(Cari { cari }) = query.map_err(|_| buruk("Tidak valid"))?;
    if cari.chars().count() > 50 {
        return Err(buruk("Terlalu panjang"));
    }
    if cari.contains('\0') {
        return Err(buruk("Karakter tidak diizinkan"));
    }

    // Input dikirim sebagai parameter $1, tidak pernah disambung ke teks SQL.
    let hasil = sqlx::query_as(
        "SELECT id, nomor_urut, nama_ketua, prodi_ketua, nama_wakil, prodi_wakil, visi \
         FROM candidates \
         WHERE nama_ketua ILIKE '%' || $1 || '%' OR nama_wakil ILIKE '%' || $1 || '%' \
         ORDER BY nomor_urut",
    )
    .bind(&cari)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(hasil))
}
