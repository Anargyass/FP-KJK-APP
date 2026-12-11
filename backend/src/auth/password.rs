use argon2::{Argon2, PasswordHasher, PasswordVerifier};

/// Hash sandi dengan argon2id. Hasilnya string PHC (algoritma, parameter, salt, hash).
pub fn hash(password: &str) -> Result<String, String> {
    // Bawaan crate: argon2id, memori 19 MiB, 2 putaran (rekomendasi OWASP). Salt acak.
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|error| error.to_string())
}

/// Fungsi ini sengaja berat (CPU). Dari handler, panggil lewat `spawn_blocking`.
///
/// Cocokkan sandi dengan hash tersimpan. Hash rusak dianggap tidak cocok.
pub fn verify(password: &str, stored_hash: &str) -> bool {
    Argon2::default()
        .verify_password(password.as_bytes(), stored_hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memakai_argon2id() {
        assert!(hash("rahasia-123").unwrap().starts_with("$argon2id$"));
    }

    #[test]
    fn sandi_benar_diterima_dan_salah_ditolak() {
        let h = hash("rahasia-123").unwrap();
        assert!(verify("rahasia-123", &h));
        assert!(!verify("rahasia-124", &h));
        assert!(!verify("", &h));
    }

    #[test]
    fn salt_berbeda_tiap_kali() {
        assert_ne!(hash("sama").unwrap(), hash("sama").unwrap());
    }

    #[test]
    fn hash_rusak_ditolak_tanpa_panic() {
        assert!(!verify("apa", "bukan-hash"));
    }
}
