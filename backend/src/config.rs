use std::fmt;

use base64::{Engine, engine::general_purpose::STANDARD};

/// Pengaturan dari environment.
pub struct Config {
    pub database_url: String,
    /// Kunci AES-256 untuk secret TOTP.
    pub totp_enc_key: [u8; 32],
    pub totp_issuer: String,
    pub cookie_secure: bool,
    pub port: u16,
    pub log_level: String,
    /// Status pemilihan awal saat seed: `draft` atau `dibuka`.
    pub seed_status: String,
    /// Panitia boleh mereset voting yang sudah ditutup (simulasi berulang). Bawaan: mati.
    pub izinkan_reset: bool,
}

/// `Debug` ditulis manual supaya rahasia tidak pernah ikut tercetak.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[rahasia]")
            .field("totp_enc_key", &"[rahasia]")
            .field("port", &self.port)
            .field("cookie_secure", &self.cookie_secure)
            .field("izinkan_reset", &self.izinkan_reset)
            .finish_non_exhaustive()
    }
}

/// PORT saja; dipakai juga oleh subcommand `healthcheck`.
pub fn port(nilai: Option<String>) -> Result<u16, String> {
    match nilai.filter(|v| !v.trim().is_empty()) {
        Some(v) => match v.parse() {
            Ok(p) if p > 0 => Ok(p),
            _ => Err("PORT harus angka 1-65535".into()),
        },
        None => Ok(8080),
    }
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Dipisah dari `from_env` supaya bisa diuji tanpa mengubah environment proses.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        // Nilai kosong dianggap tidak diisi.
        let get = |key: &str| get(key).filter(|value| !value.trim().is_empty());
        let required = |key: &str| get(key).ok_or_else(|| format!("{key} wajib diisi"));

        // Pesan error tidak pernah memuat isi kunci.
        let totp_enc_key: [u8; 32] = STANDARD
            .decode(required("TOTP_ENC_KEY")?.trim())
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or("TOTP_ENC_KEY harus 32 byte dalam base64 (openssl rand -base64 32)")?;

        let cookie_secure = match get("COOKIE_SECURE").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => return Err("COOKIE_SECURE harus true atau false".into()),
        };
        let izinkan_reset = match get("IZINKAN_RESET").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => return Err("IZINKAN_RESET harus true atau false".into()),
        };
        let seed_status = get("SEED_STATUS").unwrap_or_else(|| "draft".into());
        if seed_status != "draft" && seed_status != "dibuka" {
            return Err("SEED_STATUS harus draft atau dibuka".into());
        }

        Ok(Self {
            database_url: required("DATABASE_URL")?,
            totp_enc_key,
            totp_issuer: get("TOTP_ISSUER").unwrap_or_else(|| "Pemira".into()),
            cookie_secure,
            port: port(get("PORT"))?,
            log_level: get("LOG_LEVEL").unwrap_or_else(|| "info".into()),
            seed_status,
            izinkan_reset,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // 32 byte nol dalam base64: contoh untuk tes saja.
    const KUNCI: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    const DB: (&str, &str) = ("DATABASE_URL", "postgres://u:sandiku@db/x");

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let map: HashMap<_, _> = pairs.iter().copied().collect();
        Config::from_lookup(|k| map.get(k).map(|v| v.to_string()))
    }

    #[test]
    fn nilai_bawaan() {
        let c = load(&[DB, ("TOTP_ENC_KEY", KUNCI)]).unwrap();
        assert_eq!((c.port, c.cookie_secure, c.izinkan_reset), (8080, false, false));
        let nyala = load(&[DB, ("TOTP_ENC_KEY", KUNCI), ("IZINKAN_RESET", "true")]).unwrap();
        assert!(nyala.izinkan_reset);
        assert_eq!(
            (c.seed_status.as_str(), c.totp_issuer.as_str()),
            ("draft", "Pemira")
        );
    }

    #[test]
    fn kunci_wajib_dan_harus_32_byte() {
        for kunci in ["", "bukan base64!", "QUJDRA=="] {
            let e = load(&[DB, ("TOTP_ENC_KEY", kunci)]).unwrap_err();
            assert!(e.contains("TOTP_ENC_KEY"), "{e}");
            assert!(kunci.is_empty() || !e.contains(kunci));
        }
        assert!(load(&[DB]).is_err());
    }

    #[test]
    fn nilai_salah_ditolak() {
        let k = ("TOTP_ENC_KEY", KUNCI);
        assert!(load(&[k]).is_err());
        for salah in [
            ("PORT", "abc"),
            ("PORT", "0"),
            ("COOKIE_SECURE", "ya"),
            ("IZINKAN_RESET", "ya"),
            ("SEED_STATUS", "ditutup"),
        ] {
            assert!(load(&[DB, k, salah]).is_err(), "{salah:?}");
        }
    }

    #[test]
    fn debug_tidak_membocorkan_rahasia() {
        let teks = format!("{:?}", load(&[DB, ("TOTP_ENC_KEY", KUNCI)]).unwrap());
        assert!(!teks.contains("sandiku") && !teks.contains("AAAA") && !teks.contains("0, 0"));
    }
}
