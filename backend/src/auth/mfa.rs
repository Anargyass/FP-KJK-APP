use std::{collections::HashMap, sync::Mutex};

use totp_rs::{Builder, Secret, Totp};

/// Langkah waktu terakhir yang sudah dipakai tiap user, di memori.
/// Satu kode TOTP hanya berlaku sekali (RFC 6238).
#[derive(Default)]
pub struct Terpakai(Mutex<HashMap<i64, u64>>);

impl Terpakai {
    /// `false` bila langkah ini, atau yang lebih baru, sudah pernah dipakai.
    pub fn pakai(&self, user_id: i64, langkah: u64) -> bool {
        let mut peta = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if peta.get(&user_id).is_some_and(|&lama| langkah <= lama) {
            return false;
        }
        peta.insert(user_id, langkah);
        true
    }
}

/// Buat secret TOTP baru (160 bit) dalam base32, untuk disimpan di database.
pub fn generate_secret() -> String {
    Secret::generate().to_base32()
}

/// URL `otpauth://` yang dijadikan QR dan dipindai aplikasi autentikator.
pub fn otpauth_url(secret: &str, issuer: &str, account: &str) -> Result<String, String> {
    if account.is_empty() {
        return Err("nama akun wajib diisi".into());
    }
    builder(secret)?
        .with_issuer(Some(issuer))
        .with_account_name(account)
        .build()
        .map_err(|error| error.to_string())?
        .to_url()
        .map_err(|error| error.to_string())
}

/// Cek kode 6 digit pada waktu `now` (detik Unix). Toleransi 1 langkah (30 detik).
/// Mengembalikan nomor langkah yang cocok; pemanggil wajib menolak langkah yang
/// sudah pernah dipakai (RFC 6238: satu kode hanya sekali).
pub fn verify_code(secret: &str, code: &str, now: u64) -> Option<u64> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    totp(secret).ok()?.check(code, now)
}

/// Pengaturan TOTP: SHA1, 6 digit, 30 detik, toleransi 1 langkah (dipahami semua
/// aplikasi autentikator).
fn builder(secret: &str) -> Result<Builder, String> {
    let secret = Secret::try_from_base32(secret).map_err(|error| error.to_string())?;
    Ok(Builder::new().with_secret(secret))
}

fn totp(secret: &str) -> Result<Totp, String> {
    builder(secret)?.build().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Secret contoh dari RFC 6238 ("12345678901234567890") dalam base32.
    const RFC: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn cocok_dengan_vektor_uji_rfc_6238() {
        assert_eq!(verify_code(RFC, "287082", 59), Some(1));
    }

    #[test]
    fn toleransi_satu_langkah_saja() {
        assert_eq!(verify_code(RFC, "287082", 59 + 30), Some(1));
        assert_eq!(verify_code(RFC, "287082", 59 + 90), None);
    }

    #[test]
    fn kode_salah_atau_format_salah_ditolak() {
        for kode in ["000000", "28708", "2870820", "28708a", "287 082", ""] {
            assert_eq!(verify_code(RFC, kode, 59), None, "{kode}");
        }
        assert_eq!(verify_code("!!bukan-base32", "287082", 59), None);
    }

    #[test]
    fn secret_baru_acak_dan_32_karakter() {
        let a = generate_secret();
        assert_eq!(a.len(), 32);
        assert_ne!(a, generate_secret());
    }

    #[test]
    fn url_berisi_secret_dan_issuer() {
        let url = otpauth_url(RFC, "Pemira", "panitia1").unwrap();
        assert!(url.starts_with("otpauth://totp/"));
        assert!(url.contains(RFC) && url.contains("issuer=Pemira") && url.contains("panitia1"));
    }

    #[test]
    fn langkah_hanya_sekali_per_user() {
        let t = Terpakai::default();
        assert!(t.pakai(1, 10));
        assert!(!t.pakai(1, 10));
        assert!(!t.pakai(1, 9));
        assert!(t.pakai(1, 11));
        assert!(t.pakai(2, 10));
    }

    #[test]
    fn url_menolak_akun_kosong() {
        assert!(otpauth_url(RFC, "Pemira", "").is_err());
    }
}
