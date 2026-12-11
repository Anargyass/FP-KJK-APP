use std::fmt;

/// Pengaturan dari environment.
pub struct Config {
    pub database_url: String,
    pub session_secret: String,
    pub port: u16,
    pub log_level: String,
    pub totp_issuer: String,
}

/// `Debug` ditulis manual supaya rahasia tidak pernah ikut tercetak.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[rahasia]")
            .field("session_secret", &"[rahasia]")
            .field("port", &self.port)
            .field("log_level", &self.log_level)
            .field("totp_issuer", &self.totp_issuer)
            .finish()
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

        let session_secret = required("SESSION_SECRET")?;
        if session_secret.len() < 32 {
            return Err("SESSION_SECRET minimal 32 karakter".into());
        }
        let port = match get("PORT") {
            Some(value) => value.parse().map_err(|_| "PORT harus angka 1-65535")?,
            None => 8080,
        };

        Ok(Self {
            database_url: required("DATABASE_URL")?,
            session_secret,
            port,
            log_level: get("LOG_LEVEL").unwrap_or_else(|| "info".into()),
            totp_issuer: get("TOTP_ISSUER").unwrap_or_else(|| "Pemira".into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let map: HashMap<_, _> = pairs.iter().copied().collect();
        Config::from_lookup(|k| map.get(k).map(|v| v.to_string()))
    }

    #[test]
    fn port_dan_opsi_lain_punya_nilai_bawaan() {
        let c = load(&[("DATABASE_URL", "postgres://a"), ("SESSION_SECRET", SECRET)]).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.log_level, "info");
        assert_eq!(c.totp_issuer, "Pemira");
    }

    #[test]
    fn port_bisa_diatur_dan_yang_salah_ditolak() {
        let base = [("DATABASE_URL", "postgres://a"), ("SESSION_SECRET", SECRET)];
        let ok = load(&[base[0], base[1], ("PORT", "3001")]).unwrap();
        assert_eq!(ok.port, 3001);
        assert!(load(&[base[0], base[1], ("PORT", "abc")]).is_err());
    }

    #[test]
    fn variabel_wajib_harus_ada_dan_tidak_kosong() {
        assert!(load(&[("SESSION_SECRET", SECRET)]).is_err());
        assert!(load(&[("DATABASE_URL", "postgres://a")]).is_err());
        assert!(load(&[("DATABASE_URL", ""), ("SESSION_SECRET", SECRET)]).is_err());
    }

    #[test]
    fn session_secret_pendek_ditolak() {
        assert!(
            load(&[
                ("DATABASE_URL", "postgres://a"),
                ("SESSION_SECRET", "pendek")
            ])
            .is_err()
        );
    }

    #[test]
    fn debug_tidak_membocorkan_rahasia() {
        let c = load(&[
            ("DATABASE_URL", "postgres://u:sandiku@db/x"),
            ("SESSION_SECRET", SECRET),
        ])
        .unwrap();
        let teks = format!("{c:?}");
        assert!(!teks.contains("sandiku") && !teks.contains(SECRET));
    }
}
