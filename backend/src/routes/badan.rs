//! Aturan body (KONTRAK A0): POST/PUT wajib JSON, maksimal 8 KB.

use axum::{
    body::Bytes,
    extract::{FromRequest, Request},
    http::{Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;

use crate::error::AppError;

pub const BATAS_BODY: usize = 8 * 1024;

fn terlalu_besar() -> AppError {
    AppError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "TERLALU_BESAR",
        "Data terlalu besar",
    )
}

/// Form lintas situs tidak bisa mengirim JSON, jadi ini juga lapis anti-CSRF.
pub async fn wajib_json(req: Request, next: Next) -> Response {
    if matches!(*req.method(), Method::POST | Method::PUT) {
        let json = req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"));
        if !json {
            return AppError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "JENIS_TIDAK_DIDUKUNG",
                "Format harus JSON",
            )
            .into_response();
        }
    }
    next.run(req).await
}

/// Body JSON bertipe `T` dengan error seragam.
pub struct Badan<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Badan<T> {
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = Bytes::from_request(req, state).await.map_err(|e| {
            if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                terlalu_besar()
            } else {
                AppError::validasi([("body", "Data tidak terbaca")])
            }
        })?;
        serde_json::from_slice(&bytes)
            .map(Badan)
            .map_err(|_| AppError::validasi([("body", "Format data tidak sesuai")]))
    }
}
