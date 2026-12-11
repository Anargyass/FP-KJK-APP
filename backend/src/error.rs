//! Bentuk error seragam (KONTRAK A0): `{ "kode", "message", "errors"? }`.

use std::collections::BTreeMap;

use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AppError {
    #[serde(skip)]
    pub status: StatusCode,
    pub kode: &'static str,
    pub message: &'static str,
    /// Hanya ada pada `VALIDASI`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<BTreeMap<&'static str, &'static str>>,
    /// Isi header `Retry-After` (detik) untuk 429.
    #[serde(skip)]
    pub retry_after: Option<u64>,
}

impl AppError {
    pub fn new(status: StatusCode, kode: &'static str, message: &'static str) -> Self {
        Self {
            status,
            kode,
            message,
            errors: None,
            retry_after: None,
        }
    }

    pub fn validasi(errors: impl IntoIterator<Item = (&'static str, &'static str)>) -> Self {
        let mut e = Self::new(StatusCode::BAD_REQUEST, "VALIDASI", "Data belum lengkap");
        e.errors = Some(errors.into_iter().collect());
        e
    }

    pub fn terlalu_sering(detik: u64) -> Self {
        let mut e = Self::new(
            StatusCode::TOO_MANY_REQUESTS,
            "TERLALU_SERING",
            "Terlalu sering mencoba, tunggu sebentar",
        );
        e.retry_after = Some(detik);
        e
    }

    pub fn konflik(kode: &'static str, pesan: &'static str) -> Self {
        Self::new(StatusCode::CONFLICT, kode, pesan)
    }

    pub fn tidak_ditemukan() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "TIDAK_DITEMUKAN",
            "Data tidak ditemukan",
        )
    }

    /// 500: detail hanya ke log, pengguna menerima pesan umum.
    pub fn server(detail: impl std::fmt::Display) -> Self {
        tracing::error!(error = %detail, "kesalahan server");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "SERVER",
            "Terjadi kesalahan, coba lagi",
        )
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::server(error)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let retry_after = self.retry_after;
        let mut response = (self.status, Json(self)).into_response();
        if let Some(detik) = retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, detik.into());
        }
        response
    }
}
