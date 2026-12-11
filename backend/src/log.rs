//! Log JSON ke stdout, satu objek per baris (KONTRAK B4).

use std::io::Write;

use chrono::{SecondsFormat, Utc};
use serde_json::{Map, Value, json};
use tracing_subscriber::EnvFilter;

/// Log umum aplikasi (bukan event keamanan).
pub fn pasang(level: &str) {
    tracing_subscriber::fmt()
        .json()
        .flatten_event(true)
        .with_env_filter(EnvFilter::new(level))
        .init();
}

/// Enam event tetap. Anggota log membuat alert dari nama-nama ini.
#[derive(Debug, Clone, Copy)]
pub enum Event {
    LoginGagal,
    LoginSukses,
    MfaGagal,
    AksesDitolak,
    AksiPanitia,
    SuaraMasuk,
}

impl Event {
    fn nama(self) -> &'static str {
        match self {
            Self::LoginGagal => "login_gagal",
            Self::LoginSukses => "login_sukses",
            Self::MfaGagal => "mfa_gagal",
            Self::AksesDitolak => "akses_ditolak",
            Self::AksiPanitia => "aksi_panitia",
            Self::SuaraMasuk => "suara_masuk",
        }
    }

    fn level(self) -> &'static str {
        match self {
            Self::LoginGagal | Self::MfaGagal | Self::AksesDitolak => "WARN",
            _ => "INFO",
        }
    }
}

/// Data request yang ikut di setiap event.
#[derive(Debug, Clone, Default)]
pub struct Konteks {
    pub request_id: String,
    pub ip: String,
    pub method: String,
    /// Tanpa query string.
    pub path: String,
    pub user_id: Option<i64>,
    pub role: Option<String>,
}

/// Susun satu baris event. `tambahan` berupa objek JSON berisi field khusus event.
/// Jangan pernah memasukkan sandi, kode TOTP, token, kode tanda terima, atau pilihan.
pub fn baris(event: Event, k: &Konteks, status: u16, tambahan: Value) -> String {
    let mut obj = Map::new();
    // Field khusus dimasukkan dulu supaya tidak bisa menimpa field tetap.
    if let Value::Object(extra) = tambahan {
        obj.extend(extra);
    }
    let tetap = json!({
        "timestamp": Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        "level": event.level(),
        "app": "pemira-api",
        "event": event.nama(),
        "request_id": k.request_id,
        "ip": k.ip,
        "method": k.method,
        "path": k.path,
        "status": status,
        "user_id": k.user_id,
        "role": k.role,
    });
    if let Value::Object(tetap) = tetap {
        obj.extend(tetap);
    }
    Value::Object(obj).to_string()
}

pub fn catat_event(event: Event, k: &Konteks, status: u16, tambahan: Value) {
    let mut line = baris(event, k, status, tambahan);
    line.push('\n');
    if let Err(error) = std::io::stdout().lock().write_all(line.as_bytes()) {
        tracing::error!(%error, "gagal menulis event log");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_tetap_lengkap_dan_satu_baris() {
        let k = Konteks {
            path: "/api/auth/login".into(),
            ..Default::default()
        };
        let line = baris(
            Event::LoginGagal,
            &k,
            401,
            json!({"username": "a\n{\"event\":\"palsu\"}", "event": "palsu", "alasan": "tidak_ada"}),
        );
        assert!(!line.contains('\n'));
        let v: Value = serde_json::from_str(&line).unwrap();
        for field in [
            "timestamp",
            "level",
            "app",
            "event",
            "request_id",
            "ip",
            "method",
            "path",
            "status",
            "user_id",
            "role",
        ] {
            assert!(v.get(field).is_some(), "{field}");
        }
        assert_eq!(v["event"], "login_gagal");
        assert_eq!(v["level"], "WARN");
        assert_eq!(v["alasan"], "tidak_ada");
        assert!(v["user_id"].is_null());
    }
}
