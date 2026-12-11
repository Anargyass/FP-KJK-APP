//! GET /api/pemilihan (KONTRAK A3).

use axum::{Json, extract::State};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Value, json};

use crate::{
    AppState,
    auth::{
        guard::{Info, SEMUA, wajib_role},
        sesi::Sesi,
    },
    error::AppError,
};

pub async fn lihat(
    State(state): State<AppState>,
    sesi: Sesi,
    info: Info,
) -> Result<Json<Value>, AppError> {
    wajib_role(&sesi, info, SEMUA)?;
    let (nama, status, dibuka, ditutup): (
        String,
        String,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
    ) = sqlx::query_as("SELECT nama, status, dibuka_at, ditutup_at FROM pemilihan WHERE id = 1")
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(AppError::tidak_ditemukan)?;
    let iso = |t: Option<DateTime<Utc>>| t.map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true));
    Ok(Json(json!({
        "nama": nama,
        "status": status,
        "dibuka_at": iso(dibuka),
        "ditutup_at": iso(ditutup),
    })))
}
