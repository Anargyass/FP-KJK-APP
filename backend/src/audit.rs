use std::{io::Write, net::IpAddr};

use chrono::{SecondsFormat, Utc};
use serde::Serialize;
use serde_json::Value;

/// Satu kejadian keamanan. Satu baris JSON di stdout, dibaca oleh tim log.
/// Jangan pernah memasukkan sandi, kode OTP, secret, atau pilihan suara ke `detail`.
#[derive(Debug, Serialize)]
pub struct AuditEvent {
    pub ts: String,
    pub event: String,
    pub user_id: Option<String>,
    pub role: String,
    pub ip: IpAddr,
    pub detail: Value,
}

impl AuditEvent {
    pub fn new(event: &str, user_id: Option<&str>, role: &str, ip: IpAddr, detail: Value) -> Self {
        Self {
            ts: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
            event: event.to_owned(),
            user_id: user_id.map(str::to_owned),
            role: role.to_owned(),
            ip,
            detail,
        }
    }

    pub fn write_to(&self, out: &mut impl Write) -> std::io::Result<()> {
        // Disusun penuh dulu supaya satu kejadian ditulis sebagai satu baris utuh.
        let mut line = serde_json::to_vec(self)?;
        line.push(b'\n');
        out.write_all(&line)
    }

    /// Tulis ke stdout. Gagal menulis dilaporkan lewat tracing, bukan panic.
    pub fn emit(&self) {
        if let Err(error) = self.write_to(&mut std::io::stdout().lock()) {
            tracing::error!(%error, "gagal menulis audit log");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tulis(e: AuditEvent) -> String {
        let mut buf = Vec::new();
        e.write_to(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn satu_baris_json_dengan_field_lengkap() {
        let ip = "10.0.0.5".parse().unwrap();
        let out = tulis(AuditEvent::new(
            "login_gagal",
            Some("u1"),
            "pemilih",
            ip,
            json!({"alasan": "sandi"}),
        ));
        assert!(out.ends_with('\n') && out.matches('\n').count() == 1);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["event"], "login_gagal");
        assert_eq!(v["user_id"], "u1");
        assert_eq!(v["role"], "pemilih");
        assert_eq!(v["ip"], "10.0.0.5");
        assert_eq!(v["detail"]["alasan"], "sandi");
        assert!(chrono::DateTime::parse_from_rfc3339(v["ts"].as_str().unwrap()).is_ok());
        assert_eq!(v.as_object().unwrap().len(), 6);
    }

    #[test]
    fn tanpa_user_ditulis_null_dan_baris_baru_tidak_bisa_disuntikkan() {
        let ip = "::1".parse().unwrap();
        let out = tulis(AuditEvent::new(
            "x\n{\"event\":\"palsu\"}",
            None,
            "anonim",
            ip,
            Value::Null,
        ));
        assert_eq!(out.matches('\n').count(), 1);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert!(v["user_id"].is_null());
    }
}
