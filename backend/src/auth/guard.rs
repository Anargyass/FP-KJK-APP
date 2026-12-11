//! Penjaga: siapa yang meminta, dan boleh atau tidak.

use axum::{
    extract::{FromRequestParts, OriginalUri},
    http::{StatusCode, header, request::Parts},
};
use serde_json::json;

use super::sesi::{self, Sesi};
use crate::{
    AppState,
    error::AppError,
    log::{self, Event, Konteks},
};

pub const PEMILIH: &str = "pemilih";
pub const PANITIA: &str = "panitia";
pub const PENGAWAS: &str = "pengawas";
/// Semua role (tetap wajib MFA untuk admin).
pub const SEMUA: &[&str] = &[PEMILIH, PANITIA, PENGAWAS];

/// Data request untuk log. IP dan request id diisi Nginx (nilai klien ditimpa di sana).
pub struct Info(pub Konteks);

impl<S: Send + Sync> FromRequestParts<S> for Info {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let header = |nama: &str| {
            parts
                .headers
                .get(nama)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_string()
        };
        // `OriginalUri` tetap utuh walau route disarangkan; `path()` tanpa query.
        let path = parts
            .extensions
            .get::<OriginalUri>()
            .map_or_else(|| parts.uri.path(), |u| u.0.path())
            .to_string();
        Ok(Info(Konteks {
            request_id: header("x-request-id"),
            ip: header("x-real-ip"),
            method: parts.method.to_string(),
            path,
            ..Default::default()
        }))
    }
}

/// Token dari header `Cookie`, bila ada.
pub fn token(parts: &axum::http::HeaderMap) -> Option<&str> {
    parts
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(sesi::token_dari)
}

/// Sesi apa pun yang masih berlaku, termasuk admin yang belum MFA.
/// Route fitur wajib melanjutkan dengan `wajib_role`.
impl FromRequestParts<AppState> for Sesi {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let belum = || {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "BELUM_LOGIN",
                "Silakan masuk dulu",
            )
        };
        let token = token(&parts.headers).ok_or_else(belum)?;
        sesi::cari(&state.db, token).await?.ok_or_else(belum)
    }
}

/// MFA dicek dulu, baru role. Penolakan dicatat sebagai `akses_ditolak`.
pub fn wajib_role(sesi: &Sesi, info: Info, boleh: &[&str]) -> Result<Konteks, AppError> {
    let mut k = info.0;
    k.user_id = Some(sesi.user_id);
    k.role = Some(sesi.role.clone());

    let error = if !sesi.mfa_ok {
        AppError::new(StatusCode::UNAUTHORIZED, "PERLU_MFA", "Verifikasi MFA dulu")
    } else if !boleh.contains(&sesi.role.as_str()) {
        AppError::new(
            StatusCode::FORBIDDEN,
            "AKSES_DITOLAK",
            "Kamu tidak punya akses ke fitur ini",
        )
    } else {
        return Ok(k);
    };
    log::catat_event(
        Event::AksesDitolak,
        &k,
        error.status.as_u16(),
        json!({ "butuh_role": boleh }),
    );
    Err(error)
}
